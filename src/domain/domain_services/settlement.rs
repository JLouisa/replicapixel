//! What happens after fal answers: recording the output or the failure,
//! refunding failures, and copying the finished files to S3.
//!
//! fal's webhooks, the background copies and the sweep for stuck generations
//! (`tasks::settle_stuck`) all go through here. Each change of state is one
//! conditional update, made together with its refund, so whichever of them
//! gets there first wins and nothing is refunded twice.

use bytes::Bytes;
use loco_rs::{prelude::*, storage::StorageError};
use sea_orm::TransactionTrait;
use std::path::Path;
use thiserror::Error;

use crate::{
    domain::domain_services::video_generation::{VideoGenerationService, VideoProcessingError},
    models::{
        _entities::sea_orm_active_enums::Status, user_credits::CostCreditsTrait, ImageEntity,
        ImageModel, TrainingModelEntity, TrainingModelModel, UserCreditEntity, VideoEntity,
        VideoModel,
    },
    service::fal_ai::fal_client::download_client,
};

// ------------------------------------------------------------ fal's answer

/// Records what fal made for an image: its URL (the image is Processing until
/// its copy to S3 completes it), or `None` when it failed, which refunds it.
/// `None` back means the image was settled already.
pub async fn settle_image(
    db: &DatabaseConnection,
    image: &ImageModel,
    image_url: Option<String>,
) -> Result<Option<ImageModel>> {
    let txn = db.begin().await?;
    let Some(settled) = ImageEntity::settle_from_webhook(&txn, image.id, image_url).await? else {
        txn.rollback().await?;
        return Ok(None);
    };
    if settled.status == Status::Failed {
        UserCreditEntity::add_credits(&txn, image.user_id, image.cost(), 0).await?;
    }
    txn.commit().await?;
    Ok(Some(settled))
}

/// Records what fal made for a video, like [`settle_image`].
pub async fn settle_video(
    db: &DatabaseConnection,
    video: &VideoModel,
    video_url: Option<String>,
) -> Result<Option<VideoModel>> {
    let txn = db.begin().await?;
    let Some(settled) = VideoEntity::settle_from_webhook(&txn, video.id, video_url).await? else {
        txn.rollback().await?;
        return Ok(None);
    };
    if settled.status == Status::Failed {
        UserCreditEntity::add_credits(&txn, video.user_id, video.cost(), 0).await?;
    }
    txn.commit().await?;
    Ok(Some(settled))
}

/// Records what fal made for a training: its LoRA file (the model is
/// Completed), or `None` when it failed, which gives the training back and
/// deletes the uploaded photos. `None` back means it was settled already.
pub async fn settle_training(
    ctx: &AppContext,
    training: &TrainingModelModel,
    lora: Option<String>,
) -> Result<Option<TrainingModelModel>> {
    let txn = ctx.db.begin().await?;
    let Some(settled) = TrainingModelEntity::settle_from_webhook(&txn, training.id, lora).await?
    else {
        txn.rollback().await?;
        return Ok(None);
    };
    if settled.training_status == Status::Failed {
        UserCreditEntity::add_credits(&txn, training.user_id, 0, 1).await?;
    }
    txn.commit().await?;

    // The uploaded photos are only needed for training.
    if settled.training_status == Status::Failed {
        let deleted = match ctx.storage.as_store_err("aws") {
            Ok(aws) => aws.delete(Path::new(&settled.s3_key)).await,
            Err(err) => Err(err),
        };
        if let Err(err) = deleted {
            tracing::warn!(training = %settled.pid, error = %err, "could not delete the training photos");
        }
    }
    Ok(Some(settled))
}

/// Gives a claimed training back when it never reached fal: the model is
/// Pending again, so the user can retry, and the training is refunded. False
/// back means the model was not claimed, so there was nothing to give back.
pub async fn give_training_back(
    db: &DatabaseConnection,
    training_id: i32,
    user_id: i32,
) -> Result<bool> {
    let txn = db.begin().await?;
    let released = TrainingModelEntity::release_training_claim(&txn, training_id).await?;
    if released {
        UserCreditEntity::add_credits(&txn, user_id, 0, 1).await?;
    }
    txn.commit().await?;
    Ok(released)
}

// ------------------------------------------------------------ copies to S3

/// How an attempt to copy an item fal made to S3 ended.
#[derive(Debug)]
pub enum CopyOutcome {
    /// Copied: the item is Completed.
    Completed,
    /// Given up on: the item is Failed and refunded.
    Refunded,
    /// Completed or given up on by someone else in the meantime.
    AlreadySettled,
    /// Not copied this time, but worth trying again.
    TryAgain(Error),
}

/// Why a copy to S3 did not happen.
#[derive(Debug, Error)]
enum CopyError {
    #[error("fal gave no file to copy")]
    NoSource,
    #[error("downloading the file from fal failed: {0}")]
    Download(#[from] reqwest::Error),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Thumbnail(#[from] VideoProcessingError),
}

impl CopyError {
    /// Whether trying again can never work: there is no file, or fal no
    /// longer has it (it answers 4xx, e.g. once the file expired).
    fn is_permanent(&self) -> bool {
        match self {
            Self::NoSource => true,
            Self::Download(err) => err.status().is_some_and(|status| status.is_client_error()),
            Self::Storage(_) | Self::Thumbnail(_) => false,
        }
    }
}

/// Copies an image fal made to S3 and completes it. When that can never work
/// (fal no longer has the file), or it failed and `give_up` is set, the image
/// is failed and refunded instead.
pub async fn copy_image(
    ctx: &AppContext,
    image: &ImageModel,
    give_up: bool,
) -> Result<CopyOutcome> {
    let copied = async {
        let source = image.image_url_fal.as_deref().ok_or(CopyError::NoSource)?;
        let bytes = download(source).await?;
        ctx.storage
            .as_store_err("aws")?
            .upload(Path::new(&image.image_s3_key), &bytes)
            .await?;
        Ok::<_, CopyError>(())
    }
    .await;

    match copied {
        Ok(()) => Ok(match ImageEntity::complete_copy(&ctx.db, image.id).await? {
            Some(_) => CopyOutcome::Completed,
            None => CopyOutcome::AlreadySettled,
        }),
        Err(err) if give_up || err.is_permanent() => {
            tracing::warn!(image = %image.pid, error = %err, "giving up on copying the image to S3; refunding it");
            let txn = ctx.db.begin().await?;
            let failed = ImageEntity::fail_copy(&txn, image.id).await?.is_some();
            if failed {
                UserCreditEntity::add_credits(&txn, image.user_id, image.cost(), 0).await?;
            }
            txn.commit().await?;
            Ok(if failed {
                CopyOutcome::Refunded
            } else {
                CopyOutcome::AlreadySettled
            })
        }
        Err(err) => Ok(CopyOutcome::TryAgain(Error::wrap(err))),
    }
}

/// Copies a video fal made, and a thumbnail made from it, to S3 and completes
/// it. Gives up like [`copy_image`].
pub async fn copy_video(
    ctx: &AppContext,
    video: &VideoModel,
    give_up: bool,
) -> Result<CopyOutcome> {
    match copy_video_files(ctx, video).await {
        Ok(()) => Ok(match VideoEntity::complete_copy(&ctx.db, video.id).await? {
            Some(_) => CopyOutcome::Completed,
            None => CopyOutcome::AlreadySettled,
        }),
        Err(err) if give_up || err.is_permanent() => {
            tracing::warn!(video = %video.pid, error = %err, "giving up on copying the video to S3; refunding it");
            let txn = ctx.db.begin().await?;
            let failed = VideoEntity::fail_copy(&txn, video.id).await?.is_some();
            if failed {
                UserCreditEntity::add_credits(&txn, video.user_id, video.cost(), 0).await?;
            }
            txn.commit().await?;
            Ok(if failed {
                CopyOutcome::Refunded
            } else {
                CopyOutcome::AlreadySettled
            })
        }
        Err(err) => Ok(CopyOutcome::TryAgain(Error::wrap(err))),
    }
}

async fn copy_video_files(ctx: &AppContext, video: &VideoModel) -> Result<(), CopyError> {
    let source = video.video_url_fal.as_deref().ok_or(CopyError::NoSource)?;
    let bytes = download(source).await?;
    // ffmpeg makes the thumbnail from a local copy.
    let local = video.storage_key_path();
    ctx.storage.upload(&local, &bytes).await?;
    let copied = async {
        let thumbnail = Bytes::from(VideoGenerationService::extract_thumbnail(video).await?);
        let aws = ctx.storage.as_store_err("aws")?;
        tokio::try_join!(
            aws.upload(Path::new(&video.video_s3_key), &bytes),
            aws.upload(Path::new(&video.thumbnail_s3_key), &thumbnail),
        )?;
        Ok(())
    }
    .await;
    if let Err(err) = ctx.storage.delete(&local).await {
        tracing::warn!(video = %video.pid, error = %err, "could not delete the local copy of the video");
    }
    copied
}

async fn download(url: &str) -> Result<Bytes, reqwest::Error> {
    download_client()
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        _entities::{images, training_models, user_credits},
        test_db,
    };
    use axum::{http::StatusCode, routing::get, Router};
    use futures::future::join_all;
    use loco_rs::{
        cache,
        environment::Environment,
        storage::{
            drivers::{mem, StoreDriver},
            strategies::single::SingleStrategy,
            Storage,
        },
    };
    use sea_orm::{ActiveValue, IntoActiveModel};
    use std::{collections::BTreeMap, sync::Arc};

    /// An app context on the test database, with S3 kept in memory.
    async fn context() -> AppContext {
        let stores: BTreeMap<String, Box<dyn StoreDriver>> = BTreeMap::from([
            ("aws".to_string(), mem::new()),
            ("default".to_string(), mem::new()),
        ]);
        AppContext {
            environment: Environment::Test,
            db: test_db::connect().await,
            queue_provider: None,
            config: Environment::Test.load().expect("load config/test.yaml"),
            mailer: None,
            storage: Arc::new(Storage::new(
                stores,
                Box::new(SingleStrategy::new("default")),
            )),
            cache: Arc::new(cache::Cache::new(cache::drivers::null::new())),
        }
    }

    /// fal's file storage: a file at /file, nothing at /gone (404), and /down
    /// answers 503.
    async fn fal_files() -> String {
        let app = Router::new()
            .route("/file", get(|| async { "image bytes" }))
            .route("/gone", get(|| async { StatusCode::NOT_FOUND }))
            .route("/down", get(|| async { StatusCode::SERVICE_UNAVAILABLE }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        url
    }

    /// A user with a credits row, and one of their images.
    async fn user_with_an_image(db: &DatabaseConnection) -> (user_credits::Model, ImageModel) {
        for credits in user_credits::Entity::find().all(db).await.unwrap() {
            let image = images::Entity::find()
                .filter(images::Column::UserId.eq(credits.user_id))
                .one(db)
                .await
                .unwrap();
            if let Some(image) = image {
                return (credits, image);
            }
        }
        panic!("the test database needs a user with credits and an image");
    }

    async fn credits(db: &DatabaseConnection, user_id: i32) -> user_credits::Model {
        user_credits::Entity::find()
            .filter(user_credits::Column::UserId.eq(user_id))
            .one(db)
            .await
            .unwrap()
            .expect("a UserCredits row")
    }

    async fn image_status(db: &DatabaseConnection, id: i32) -> Status {
        images::Entity::find_by_id(id)
            .one(db)
            .await
            .unwrap()
            .unwrap()
            .status
    }

    /// The image, Processing: fal made it at `source`, it costs 2 credits.
    async fn processing(db: &DatabaseConnection, image: &ImageModel, source: String) -> ImageModel {
        let mut active = image.clone().into_active_model();
        active.status = ActiveValue::Set(Status::Processing);
        active.image_url_fal = ActiveValue::Set(Some(source));
        active.image_cost = ActiveValue::Set(2);
        active.update(db).await.unwrap()
    }

    #[tokio::test]
    #[ignore = "needs a throwaway database, see models::test_db"]
    #[serial_test::serial(database)]
    async fn a_copied_image_is_completed_and_a_lost_one_refunded_once() {
        let ctx = context().await;
        let db = &ctx.db;
        let files = fal_files().await;
        let (original_credits, original) = user_with_an_image(db).await;

        // Copied: the file is in S3 and the image Completed.
        let image = processing(db, &original, format!("{files}/file")).await;
        let copied = copy_image(&ctx, &image, false).await.unwrap();
        let in_s3 = ctx
            .storage
            .as_store_err("aws")
            .unwrap()
            .exists(Path::new(&image.image_s3_key))
            .await
            .unwrap();
        let after_copy = image_status(db, image.id).await;

        // fal no longer has the file: ten copies at once refund it once.
        let image = processing(db, &original, format!("{files}/gone")).await;
        let before = credits(db, image.user_id).await.credit_amount;
        let lost = join_all((0..10).map(|_| copy_image(&ctx, &image, false))).await;
        let refunds = lost
            .iter()
            .filter(|outcome| matches!(outcome, Ok(CopyOutcome::Refunded)))
            .count();
        let refunded = credits(db, image.user_id).await.credit_amount - before;
        let after_lost = image_status(db, image.id).await;

        // fal cannot be reached: tried again later, until it is given up on.
        let image = processing(db, &original, format!("{files}/down")).await;
        let later = copy_image(&ctx, &image, false).await.unwrap();
        let after_later = image_status(db, image.id).await;
        let given_up = copy_image(&ctx, &image, true).await.unwrap();
        let after_given_up = image_status(db, image.id).await;

        original
            .into_active_model()
            .reset_all()
            .update(db)
            .await
            .unwrap();
        original_credits
            .into_active_model()
            .reset_all()
            .update(db)
            .await
            .unwrap();

        assert!(matches!(copied, CopyOutcome::Completed), "{copied:?}");
        assert!(in_s3);
        assert_eq!(after_copy, Status::Completed);
        assert_eq!(refunds, 1, "{lost:?}");
        assert_eq!(refunded, 2, "the image's cost, once");
        assert_eq!(after_lost, Status::Failed);
        assert!(matches!(later, CopyOutcome::TryAgain(_)), "{later:?}");
        assert_eq!(after_later, Status::Processing);
        assert!(matches!(given_up, CopyOutcome::Refunded), "{given_up:?}");
        assert_eq!(after_given_up, Status::Failed);
    }

    #[tokio::test]
    #[ignore = "needs a throwaway database, see models::test_db"]
    #[serial_test::serial(database)]
    async fn a_training_that_never_reached_fal_is_given_back_once() {
        let db = test_db::connect().await;
        let training = training_models::Entity::find()
            .one(&db)
            .await
            .unwrap()
            .expect("a TrainingModels row");
        let original_credits = credits(&db, training.user_id).await;
        // Claimed for training, but fal never got it.
        let mut claimed = training.clone().into_active_model();
        claimed.training_status = ActiveValue::Set(Status::Training);
        claimed.fal_ai_request_id = ActiveValue::Set(None);
        claimed.update(&db).await.unwrap();

        let given =
            join_all((0..10).map(|_| give_training_back(&db, training.id, training.user_id))).await;
        let gained =
            credits(&db, training.user_id).await.model_amount - original_credits.model_amount;

        training
            .into_active_model()
            .reset_all()
            .update(&db)
            .await
            .unwrap();
        original_credits
            .into_active_model()
            .reset_all()
            .update(&db)
            .await
            .unwrap();

        let given_back = given.iter().filter(|r| matches!(r, Ok(true))).count();
        assert_eq!(given_back, 1, "{given:?}");
        assert_eq!(gained, 1, "one training given back");
    }
}
