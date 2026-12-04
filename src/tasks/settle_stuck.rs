//! Settles generations whose fal webhook, or copy to S3, never came through.
//!
//! fal reports each result to a webhook, retrying for about an hour, and the
//! finished file is then copied to S3 in the background. When the site could
//! not be reached for that hour, or a copy failed (production runs copies as
//! plain background tasks, which an error or a restart loses), the item stayed
//! Pending or Processing for good, with the user's credits spent. This task
//! finds such items and settles them:
//!
//! - waiting on fal: fal is asked how the request went. A finished request is
//!   settled as its webhook would have settled it; one still queued or running
//!   is waited for until it is overdue, then cancelled and refunded.
//! - trainings claimed but never sent to fal: given back, so the user can try
//!   again.
//! - copies to S3 not done: tried again. When fal no longer has the file, or
//!   the copy still fails a day later, the item is refunded.
//!
//! The web server runs it every five minutes (`initializers::settle_stuck`);
//! by hand: `cargo loco task settle_stuck`. Only items that changed in the
//! last 7 days are looked at, so older ones are never refunded by surprise:
//! `cargo loco task settle_stuck days:30` looks further back.

use chrono::{DateTime, Utc};
use loco_rs::{
    prelude::*,
    task::{Task, TaskInfo, Vars},
};
use sea_orm::{prelude::DateTimeWithTimeZone, Condition, QueryOrder, QuerySelect};
use serde::de::DeserializeOwned;
use std::time::Duration;

use crate::{
    domain::{
        domain_services::settlement::{self, CopyOutcome},
        settings::Settings,
    },
    models::{
        _entities::{images, sea_orm_active_enums::Status, training_models, videos},
        ImageEntity, ImageModel, TrainingModelEntity, VideoEntity, VideoModel,
    },
    service::fal_ai::fal_client::{
        FalAiClient, FalModel, FalOutput, ImageOutput, QueueStatus, TrainingOutput, VideoOutput,
    },
};

/// How long a request may go without word from fal before fal is asked about
/// it, and how long it may stay in fal's queue before it is given up on.
struct Patience {
    ask_after: Duration,
    give_up_after: Duration,
}

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;

/// Images take seconds.
const IMAGES: Patience = Patience {
    ask_after: Duration::from_secs(10 * MINUTE),
    give_up_after: Duration::from_secs(2 * HOUR),
};
/// Videos take a minute or two.
const VIDEOS: Patience = Patience {
    ask_after: Duration::from_secs(20 * MINUTE),
    give_up_after: Duration::from_secs(3 * HOUR),
};
/// Trainings take a few minutes, longer when fal is busy.
const TRAININGS: Patience = Patience {
    ask_after: Duration::from_secs(45 * MINUTE),
    give_up_after: Duration::from_secs(12 * HOUR),
};
/// A copy to S3 not done this long after fal finished is tried again...
const COPY_AGAIN_AFTER: Duration = Duration::from_secs(10 * MINUTE);
/// ...and given up on, and refunded, if it still fails this long after.
const COPY_GIVE_UP_AFTER: Duration = Duration::from_secs(24 * HOUR);
/// A training claimed this long ago, but never sent to fal, is given back.
const UNSENT_TRAINING_AFTER: Duration = Duration::from_secs(30 * MINUTE);
/// How many days back to look, unless the `days` argument says otherwise.
pub const DEFAULT_DAYS: u64 = 7;
/// The most items of each kind handled in one run.
const BATCH: u64 = 50;

pub struct SettleStuck;

#[async_trait]
impl Task for SettleStuck {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "settle_stuck".to_string(),
            detail: "Settle generations whose fal webhook or copy to S3 never came through \
                     (days:N looks back N days instead of 7)"
                .to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &Vars) -> Result<()> {
        let days = match vars.cli_arg("days") {
            Ok(days) => days
                .parse::<u64>()
                .ok()
                .filter(|days| (1..=3650).contains(days))
                .ok_or_else(|| Error::string("days must be a whole number from 1 to 3650"))?,
            Err(_) => DEFAULT_DAYS,
        };
        sweep(ctx, days).await?;
        Ok(())
    }
}

/// Settles the stuck items that changed in the last `days` days.
pub async fn sweep(ctx: &AppContext, days: u64) -> Result<Report> {
    let sweep = Sweep {
        ctx,
        fal: Settings::init(ctx)?.fal_ai(),
        now: Utc::now(),
        look_back: Duration::from_secs(days * 24 * HOUR),
    };
    let report = sweep.run().await?;
    if report.is_empty() {
        tracing::debug!("no stuck generations");
    } else {
        tracing::info!(
            completed = report.completed,
            refunded = report.refunded,
            given_back = report.given_back,
            left = report.left,
            "settled stuck generations"
        );
    }
    Ok(report)
}

/// What a run did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Finished at fal and copied to S3: Completed.
    completed: usize,
    /// Failed at fal, unknown to fal, overdue or impossible to copy: refunded.
    refunded: usize,
    /// Claimed trainings that never reached fal, given back.
    given_back: usize,
    /// Still running at fal, or a copy that failed and is tried again later.
    left: usize,
}

impl Report {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn copied(&mut self, outcome: CopyOutcome, item: Uuid) {
        match outcome {
            CopyOutcome::Completed => self.completed += 1,
            CopyOutcome::Refunded => self.refunded += 1,
            CopyOutcome::AlreadySettled => {}
            CopyOutcome::TryAgain(err) => {
                tracing::warn!(%item, error = %err, "copy to S3 failed; trying again later");
                self.left += 1;
            }
        }
    }
}

/// What to do with a request fal has not reported back on.
#[derive(Debug, PartialEq)]
enum Answer {
    /// Settle it: with its output, or with `None` when it failed or was
    /// given up on.
    Settle(Option<String>),
    /// Leave it: fal is still working on it, or could not be asked.
    Wait,
}

fn give_up_if(overdue: bool) -> Answer {
    if overdue {
        Answer::Settle(None)
    } else {
        Answer::Wait
    }
}

struct Sweep<'a> {
    ctx: &'a AppContext,
    fal: FalAiClient,
    now: DateTime<Utc>,
    look_back: Duration,
}

impl Sweep<'_> {
    async fn run(&self) -> Result<Report> {
        let mut report = Report::default();
        self.images_waiting(&mut report).await?;
        self.videos_waiting(&mut report).await?;
        self.trainings_waiting(&mut report).await?;
        self.trainings_unsent(&mut report).await?;
        self.image_copies(&mut report).await?;
        self.video_copies(&mut report).await?;
        Ok(report)
    }

    async fn images_waiting(&self, report: &mut Report) -> Result<()> {
        let images = self
            .idle::<ImageEntity>(
                images::Column::Status,
                Status::Pending,
                images::Column::UpdatedAt,
                IMAGES.ask_after,
                Condition::all(),
            )
            .await?;
        for image in images {
            let overdue = self.older_than(image.updated_at, IMAGES.give_up_after);
            let request = image.fal_ai_request_id.as_deref();
            let Answer::Settle(url) = ask_fal(
                &self.fal,
                FalOutput::Image,
                request,
                overdue,
                ImageOutput::image_url,
            )
            .await
            else {
                report.left += 1;
                continue;
            };
            match settlement::settle_image(&self.ctx.db, &image, url).await {
                Ok(Some(settled)) if settled.status == Status::Processing => {
                    self.copy_image(&settled, false, report).await;
                }
                Ok(Some(_)) => report.refunded += 1,
                Ok(None) => {} // its webhook came in the meantime
                Err(err) => {
                    tracing::error!(image = %image.pid, error = %err, "could not settle the image")
                }
            }
        }
        Ok(())
    }

    async fn videos_waiting(&self, report: &mut Report) -> Result<()> {
        let videos = self
            .idle::<VideoEntity>(
                videos::Column::Status,
                Status::Pending,
                videos::Column::UpdatedAt,
                VIDEOS.ask_after,
                Condition::all(),
            )
            .await?;
        for video in videos {
            let overdue = self.older_than(video.updated_at, VIDEOS.give_up_after);
            let request = video.fal_ai_request_id.as_deref();
            let video_url = |output: VideoOutput| Some(output.video_url());
            let Answer::Settle(url) =
                ask_fal(&self.fal, FalOutput::Video, request, overdue, video_url).await
            else {
                report.left += 1;
                continue;
            };
            match settlement::settle_video(&self.ctx.db, &video, url).await {
                Ok(Some(settled)) if settled.status == Status::Processing => {
                    self.copy_video(&settled, false, report).await;
                }
                Ok(Some(_)) => report.refunded += 1,
                Ok(None) => {}
                Err(err) => {
                    tracing::error!(video = %video.pid, error = %err, "could not settle the video")
                }
            }
        }
        Ok(())
    }

    async fn trainings_waiting(&self, report: &mut Report) -> Result<()> {
        let trainings = self
            .idle::<TrainingModelEntity>(
                training_models::Column::TrainingStatus,
                Status::Training,
                training_models::Column::UpdatedAt,
                TRAININGS.ask_after,
                Condition::all().add(training_models::Column::FalAiRequestId.is_not_null()),
            )
            .await?;
        for training in trainings {
            let overdue = self.older_than(training.updated_at, TRAININGS.give_up_after);
            let request = training.fal_ai_request_id.as_deref();
            let lora_url = |output: TrainingOutput| Some(output.lora_url());
            let Answer::Settle(lora) =
                ask_fal(&self.fal, FalOutput::Training, request, overdue, lora_url).await
            else {
                report.left += 1;
                continue;
            };
            match settlement::settle_training(self.ctx, &training, lora).await {
                Ok(Some(settled)) if settled.training_status == Status::Completed => {
                    report.completed += 1;
                }
                Ok(Some(_)) => report.refunded += 1,
                Ok(None) => {}
                Err(err) => {
                    tracing::error!(training = %training.pid, error = %err, "could not settle the training")
                }
            }
        }
        Ok(())
    }

    /// Trainings claimed for fal that never got a fal request: the server
    /// stopped between the claim and the submission, or saving the request
    /// failed.
    async fn trainings_unsent(&self, report: &mut Report) -> Result<()> {
        let trainings = self
            .idle::<TrainingModelEntity>(
                training_models::Column::TrainingStatus,
                Status::Training,
                training_models::Column::UpdatedAt,
                UNSENT_TRAINING_AFTER,
                Condition::all().add(training_models::Column::FalAiRequestId.is_null()),
            )
            .await?;
        for training in trainings {
            match settlement::give_training_back(&self.ctx.db, training.id, training.user_id).await
            {
                Ok(true) => report.given_back += 1,
                Ok(false) => {}
                Err(err) => {
                    tracing::error!(training = %training.pid, error = %err, "could not give the training back")
                }
            }
        }
        Ok(())
    }

    async fn image_copies(&self, report: &mut Report) -> Result<()> {
        let images = self
            .idle::<ImageEntity>(
                images::Column::Status,
                Status::Processing,
                images::Column::UpdatedAt,
                COPY_AGAIN_AFTER,
                Condition::all(),
            )
            .await?;
        for image in images {
            let give_up = self.older_than(image.updated_at, COPY_GIVE_UP_AFTER);
            self.copy_image(&image, give_up, report).await;
        }
        Ok(())
    }

    async fn video_copies(&self, report: &mut Report) -> Result<()> {
        let videos = self
            .idle::<VideoEntity>(
                videos::Column::Status,
                Status::Processing,
                videos::Column::UpdatedAt,
                COPY_AGAIN_AFTER,
                Condition::all(),
            )
            .await?;
        for video in videos {
            let give_up = self.older_than(video.updated_at, COPY_GIVE_UP_AFTER);
            self.copy_video(&video, give_up, report).await;
        }
        Ok(())
    }

    async fn copy_image(&self, image: &ImageModel, give_up: bool, report: &mut Report) {
        match settlement::copy_image(self.ctx, image, give_up).await {
            Ok(outcome) => report.copied(outcome, image.pid),
            Err(err) => {
                tracing::error!(image = %image.pid, error = %err, "could not copy the image")
            }
        }
    }

    async fn copy_video(&self, video: &VideoModel, give_up: bool, report: &mut Report) {
        match settlement::copy_video(self.ctx, video, give_up).await {
            Ok(outcome) => report.copied(outcome, video.pid),
            Err(err) => {
                tracing::error!(video = %video.pid, error = %err, "could not copy the video")
            }
        }
    }

    /// Rows of `E` in `status` that last changed more than `age` ago (but
    /// within the look-back), oldest first, at most [`BATCH`].
    async fn idle<E: EntityTrait>(
        &self,
        status_column: E::Column,
        status: Status,
        updated_at: E::Column,
        age: Duration,
        also: Condition,
    ) -> Result<Vec<E::Model>> {
        Ok(E::find()
            .filter(status_column.eq(status))
            .filter(updated_at.lt(self.ago(age)))
            .filter(updated_at.gt(self.ago(self.look_back)))
            .filter(also)
            .order_by_asc(updated_at)
            .limit(BATCH)
            .all(&self.ctx.db)
            .await?)
    }

    fn older_than(&self, updated_at: DateTimeWithTimeZone, age: Duration) -> bool {
        updated_at < self.ago(age)
    }

    /// The time `age` before this run.
    fn ago(&self, age: Duration) -> DateTimeWithTimeZone {
        let age = chrono::Duration::from_std(age).expect("at most 10 years");
        (self.now - age).fixed_offset()
    }
}

/// Asks fal how a request it has not reported back on went. The model it
/// went to is not recorded, so it is looked for in each queue app that
/// makes `output`.
async fn ask_fal<T: DeserializeOwned>(
    fal: &FalAiClient,
    output: FalOutput,
    request_id: Option<&str>,
    overdue: bool,
    output_url: impl Fn(T) -> Option<String>,
) -> Answer {
    let Some(request_id) = request_id else {
        return give_up_if(overdue);
    };
    for model in FalModel::queue_apps_making(output) {
        let status = match fal.request_status(model, request_id).await {
            Ok(status) => status,
            Err(err) if err.is_temporary() => {
                tracing::warn!(request = request_id, app = model.queue_app(), error = %err, "could not ask fal about a request");
                continue;
            }
            // Not this app's request.
            Err(_) => continue,
        };
        return match (status.status, status.error) {
            (QueueStatus::Completed, Some(error)) => {
                tracing::info!(
                    request = request_id,
                    error,
                    "fal reports the request failed"
                );
                Answer::Settle(None)
            }
            (QueueStatus::Completed, None) => {
                fetch_output(fal, model, request_id, overdue, output_url).await
            }
            _ if overdue => {
                tracing::warn!(
                    request = request_id,
                    "giving up on a request still in fal's queue"
                );
                if let Err(err) = fal.cancel(model, request_id).await {
                    tracing::warn!(request = request_id, error = %err, "could not cancel the request");
                }
                Answer::Settle(None)
            }
            _ => Answer::Wait,
        };
    }
    // No queue knows the request, or fal could not be asked.
    give_up_if(overdue)
}

async fn fetch_output<T: DeserializeOwned>(
    fal: &FalAiClient,
    model: FalModel,
    request_id: &str,
    overdue: bool,
    output_url: impl Fn(T) -> Option<String>,
) -> Answer {
    match fal
        .request_result::<serde_json::Value>(model, request_id)
        .await
    {
        Ok(value) => Answer::Settle(
            serde_json::from_value::<T>(value)
                .ok()
                .and_then(output_url)
                .filter(|url| !url.is_empty()),
        ),
        Err(err) if err.is_temporary() && !overdue => Answer::Wait,
        Err(err) => {
            tracing::warn!(request = request_id, error = %err, "fal has no output for a finished request");
            Answer::Settle(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        extract::Path,
        http::StatusCode,
        response::IntoResponse,
        routing::{get, put},
        Json, Router,
    };
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    /// The app fake fal keeps its requests in: the second image app looked in.
    const APP: &str = "rundiffusion-fal/juggernaut-flux-lora";

    /// A fal stand-in. Its requests: "done" finished with an image, "empty"
    /// finished without one, "failed" finished with an error, "running" is in
    /// progress, "expired" finished but its result is gone, "flaky" finished
    /// but its result answers 503. Any other request is unknown (404), as is
    /// every request in other apps, and "down" answers 503 everywhere.
    /// Returns its URL and the requests it was asked to cancel.
    async fn fake_fal() -> (String, Arc<Mutex<Vec<String>>>) {
        type Request = Path<(String, String, String)>;
        let cancelled = Arc::new(Mutex::new(Vec::new()));
        let log = cancelled.clone();
        let status = |Path((owner, app, id)): Request| async move {
            if id == "down" {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            if format!("{owner}/{app}") != APP {
                return StatusCode::NOT_FOUND.into_response();
            }
            match id.as_str() {
                "done" | "empty" | "expired" | "flaky" => {
                    Json(json!({ "status": "COMPLETED", "request_id": id })).into_response()
                }
                "failed" => Json(json!({
                    "status": "COMPLETED", "error": "boom", "error_type": "runner_server_error"
                }))
                .into_response(),
                "running" => Json(json!({ "status": "IN_PROGRESS" })).into_response(),
                _ => StatusCode::NOT_FOUND.into_response(),
            }
        };
        let result = |Path((owner, app, id)): Request| async move {
            if format!("{owner}/{app}") != APP {
                return StatusCode::NOT_FOUND.into_response();
            }
            match id.as_str() {
                "done" => Json(json!({ "images": [{ "url": "https://fal.media/done.png" }] }))
                    .into_response(),
                "empty" => Json(json!({ "images": [] })).into_response(),
                "flaky" => StatusCode::SERVICE_UNAVAILABLE.into_response(),
                _ => StatusCode::NOT_FOUND.into_response(),
            }
        };
        let cancel = move |Path((_, _, id)): Request| {
            let log = log.clone();
            async move {
                log.lock().unwrap().push(id);
                Json(json!({ "status": "CANCELLATION_REQUESTED" }))
            }
        };
        let app = Router::new()
            .route("/{owner}/{app}/requests/{id}/status", get(status))
            .route("/{owner}/{app}/requests/{id}", get(result))
            .route("/{owner}/{app}/requests/{id}/cancel", put(cancel));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (url, cancelled)
    }

    async fn ask(fal: &FalAiClient, request: Option<&str>, overdue: bool) -> Answer {
        ask_fal(
            fal,
            FalOutput::Image,
            request,
            overdue,
            ImageOutput::image_url,
        )
        .await
    }

    #[tokio::test]
    async fn finds_a_request_in_any_app_and_settles_it_with_its_output() {
        let (url, _) = fake_fal().await;
        let fal = FalAiClient::for_tests(&url);
        assert_eq!(
            ask(&fal, Some("done"), false).await,
            Answer::Settle(Some("https://fal.media/done.png".into()))
        );
        assert_eq!(
            ask(&fal, Some("empty"), false).await,
            Answer::Settle(None),
            "finished without an image"
        );
    }

    #[tokio::test]
    async fn settles_failures_and_waits_for_running_requests_until_overdue() {
        let (url, cancelled) = fake_fal().await;
        let fal = FalAiClient::for_tests(&url);
        assert_eq!(ask(&fal, Some("failed"), false).await, Answer::Settle(None));
        assert_eq!(
            ask(&fal, Some("expired"), false).await,
            Answer::Settle(None),
            "finished, but fal no longer has the result"
        );
        assert_eq!(ask(&fal, Some("running"), false).await, Answer::Wait);
        assert!(cancelled.lock().unwrap().is_empty());
        assert_eq!(ask(&fal, Some("running"), true).await, Answer::Settle(None));
        assert_eq!(
            *cancelled.lock().unwrap(),
            ["running"],
            "an overdue request is cancelled at fal"
        );
    }

    #[tokio::test]
    async fn waits_while_fal_cannot_tell_until_overdue() {
        let (url, _) = fake_fal().await;
        let fal = FalAiClient::for_tests(&url);
        // Unknown to every app, fal unavailable, its result unavailable, or
        // never sent to fal at all.
        for request in [Some("unknown"), Some("down"), Some("flaky"), None] {
            assert_eq!(ask(&fal, request, false).await, Answer::Wait, "{request:?}");
            assert_eq!(
                ask(&fal, request, true).await,
                Answer::Settle(None),
                "{request:?}, overdue"
            );
        }
    }
}
