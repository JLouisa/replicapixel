#![allow(clippy::missing_errors_doc)]
#![allow(clippy::unnecessary_struct_initialization)]
#![allow(clippy::unused_async)]
use crate::domain::mailer_options::MailerOptions;
use crate::domain::website::Website;
use crate::mailers::transaction::CheckoutMailer;
use crate::models::_entities::sea_orm_active_enums::Status;
use crate::models::images::Entity as ImageEntity;
use crate::models::user_credits::CostCreditsTrait;
use crate::models::{
    ImageModel, TrainingModelEntity, TrainingModelModel, UserCreditEntity, VideoEntity, VideoModel,
};
use crate::service::aws::s3::{AwsS3, S3Key};
use crate::service::fal_ai::fal_client::{
    known_queue_apps, FalAiClient, FluxApiWebhookResponse, StatusResponse, SuccessFalVideoPayload,
    SuccessfulPayload, SuccessfulPayloadTraining,
};
use crate::service::meta::meta::{EventData, UserData};
use crate::workers::downloader::DownloadWorker;
use crate::workers::downloader::DownloadWorkerArgs;
use crate::workers::image_copy::{ImageCopyWorker, ImageCopyWorkerArgs};
use crate::workers::meta_worker::{MetaConversionApiWorker, MetaConversionApiWorkerArgs};
use crate::{
    service::stripe::stripe::StripeClient,
    service::stripe::stripe_service::{StripeServiceError, StripeWebhookService},
};
use axum::{
    body::Bytes,
    debug_handler,
    extract::{Query, State},
    http::HeaderMap,
    http::StatusCode,
    response::IntoResponse,
    Extension,
};
use loco_rs::prelude::*;
use serde::{de::DeserializeOwned, Deserialize};
use stripe::Webhook;

pub mod routes {
    use serde::Serialize;

    #[derive(Clone, Debug, Serialize)]
    pub struct Webhooks;
    impl Webhooks {
        pub const BASE: &'static str = "/api/webhooks";
        pub const API_STRIPE: &'static str = "/stripe";
        pub const API_FAL_AI_TRAINING: &'static str = "/fal-ai/training";
        pub const API_FAL_AI_IMAGE: &'static str = "/fal-ai/image";
        pub const API_FAL_AI_VIDEO: &'static str = "/fal-ai/video";
    }
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix(routes::Webhooks::BASE)
        .add(routes::Webhooks::API_STRIPE, post(stripe))
        .add(routes::Webhooks::API_FAL_AI_TRAINING, post(fal_ai_training))
        .add(routes::Webhooks::API_FAL_AI_IMAGE, post(fal_ai_image))
        .add(routes::Webhooks::API_FAL_AI_VIDEO, post(fal_ai_video))
}

#[debug_handler]
pub async fn stripe(
    Extension(stripe_client): Extension<StripeClient>,
    State(ctx): State<AppContext>,
    Extension(website): Extension<Website>,
    headers: HeaderMap,
    body: String,
) -> Result<Response> {
    // 1. Extract the Stripe signature
    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or(StripeServiceError::SignatureError)?;

    // 2. Construct the Stripe event
    let event = Webhook::construct_event(
        &body,
        signature,
        &stripe_client.settings.stripe_webhook_secret,
    )
    .map_err(|e| StripeServiceError::SignatureVerifyError(e.to_string()))?;

    // 3. Handle the webhook event
    let email_data = match StripeWebhookService::handle_webhook(event, &ctx).await? {
        Some(email_data) => email_data,
        None => return Ok((StatusCode::OK).into_response()),
    };

    //4. Send to Email
    let mailer_options = MailerOptions::new()
        .website(&website)
        .user(&email_data.user.clone().into())
        .transaction(&email_data.transaction.clone().into())
        .plan(&email_data.plan.clone().into())
        .set_stripe_receipt_url(email_data.stripe_receipt_url);
    CheckoutMailer::send_checkout_completed(&ctx, &mailer_options).await?;

    //5. Send to queue for processing for Meta
    if !cfg!(debug_assertions) {
        let user_data = UserData::new(&email_data.user);
        let meta = EventData::purchase(&email_data.user, &email_data.transaction)
            .set_user_data(&user_data);
        let worker_arg =
            MetaConversionApiWorkerArgs::new(meta, website.website_basic_info.meta_pixel);
        if let Err(e) = MetaConversionApiWorker::perform_later(&ctx, worker_arg).await {
            tracing::warn!("⚠️ Failed to queue MetaConversionApiWorker: {e}");
        }
    }

    Ok((StatusCode::OK).into_response())
}

// fal webhooks. fal retries a webhook until it gets a 2xx, and may deliver the
// same one twice at once, so each handler changes state in one conditional
// update and refunds in the same transaction, only if its update applied.

#[debug_handler]
pub async fn fal_ai_image(
    State(ctx): State<AppContext>,
    Extension(fal): Extension<FalAiClient>,
    Query(query): Query<FalWebhookQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response> {
    let webhook = match verified_webhook(&fal, &headers, &body).await {
        Ok(webhook) => webhook,
        Err(rejected) => return Ok(rejected),
    };
    let Ok(image) = ImageModel::find_by_request_id(&ctx.db, &webhook.request_id).await else {
        return Ok(unknown_request(&webhook));
    };
    if image_already_settled(&image) {
        return Ok(already_processed());
    }
    let image_url =
        webhook_output::<SuccessfulPayload>(&fal, &webhook, &query, |output| output.image_url())
            .await?;

    let txn = ctx.db.begin().await?;
    let Some(settled) = ImageEntity::settle_from_webhook(&txn, image.id, image_url).await? else {
        txn.rollback().await?;
        return Ok(already_processed());
    };
    if settled.status == Status::Failed {
        UserCreditEntity::add_credits(&txn, image.user_id, image.cost(), 0).await?;
    }
    txn.commit().await?;

    // Copy the image from fal to S3 in the background.
    if settled.status == Status::Processing {
        if let Err(e) =
            ImageCopyWorker::perform_later(&ctx, ImageCopyWorkerArgs::new(settled.pid)).await
        {
            tracing::warn!("Failed to queue ImageCopyWorker for {}: {e}", settled.pid);
        }
    }
    Ok((StatusCode::OK, "Payload successfully processed").into_response())
}

#[debug_handler]
pub async fn fal_ai_video(
    State(ctx): State<AppContext>,
    Extension(fal): Extension<FalAiClient>,
    Query(query): Query<FalWebhookQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response> {
    let webhook = match verified_webhook(&fal, &headers, &body).await {
        Ok(webhook) => webhook,
        Err(rejected) => return Ok(rejected),
    };
    let Ok(video) = VideoModel::find_by_request_id(&ctx.db, &webhook.request_id).await else {
        return Ok(unknown_request(&webhook));
    };
    if matches!(video.status, Status::Completed | Status::Failed) || video.video_url_fal.is_some() {
        return Ok(already_processed());
    }
    // A success without a video URL is a failure too: before, the video
    // stayed Processing forever and the credits were never given back.
    let video_url = webhook_output::<SuccessFalVideoPayload>(&fal, &webhook, &query, |output| {
        Some(output.video_url())
    })
    .await?;

    let txn = ctx.db.begin().await?;
    let Some(settled) = VideoEntity::settle_from_webhook(&txn, video.id, video_url).await? else {
        txn.rollback().await?;
        return Ok(already_processed());
    };
    if settled.status == Status::Failed {
        UserCreditEntity::add_credits(&txn, video.user_id, video.cost(), 0).await?;
    }
    txn.commit().await?;

    // Download the video and make its thumbnail in the background.
    if settled.status == Status::Processing {
        if let Err(e) =
            DownloadWorker::perform_later(&ctx, DownloadWorkerArgs::new(settled.pid)).await
        {
            tracing::warn!("Failed to queue DownloadWorker for {}: {e}", settled.pid);
        }
    }
    Ok((StatusCode::OK, "Payload successfully processed").into_response())
}

#[debug_handler]
pub async fn fal_ai_training(
    State(ctx): State<AppContext>,
    Extension(fal): Extension<FalAiClient>,
    Extension(s3_client): Extension<AwsS3>,
    Query(query): Query<FalWebhookQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response> {
    let webhook = match verified_webhook(&fal, &headers, &body).await {
        Ok(webhook) => webhook,
        Err(rejected) => return Ok(rejected),
    };
    let Ok(train) = TrainingModelModel::find_by_request_id(&ctx.db, &webhook.request_id).await
    else {
        return Ok(unknown_request(&webhook));
    };
    if matches!(train.training_status, Status::Completed | Status::Failed) {
        return Ok(already_processed());
    }
    // A success without a LoRA file is a failure too: before, the model was
    // marked Completed with nothing to generate with.
    let lora = webhook_output::<SuccessfulPayloadTraining>(&fal, &webhook, &query, |output| {
        Some(output.lora())
    })
    .await?;

    let txn = ctx.db.begin().await?;
    let Some(settled) = TrainingModelEntity::settle_from_webhook(&txn, train.id, lora).await?
    else {
        txn.rollback().await?;
        return Ok(already_processed());
    };
    if settled.training_status == Status::Failed {
        UserCreditEntity::add_credits(&txn, train.user_id, 0, 1).await?;
    }
    txn.commit().await?;

    // The uploaded photos are only needed for training.
    if settled.training_status == Status::Failed {
        if let Err(e) = s3_client
            .remove_object_s3_key(&S3Key::new(&settled.s3_key))
            .await
        {
            tracing::warn!(
                "Failed to delete the training photos of {}: {e}",
                settled.pid
            );
        }
    }
    //Todo Send Email to client that their model is finished training

    Ok((StatusCode::OK, "Payload successfully processed").into_response())
}

/// True once a webhook already moved the image past Pending.
fn image_already_settled(image: &ImageModel) -> bool {
    matches!(image.status, Status::Completed | Status::Failed) || image.image_url_fal.is_some()
}

/// What fal adds to the webhook URL: the fal app the request went to (see
/// `fal_client::submit_url`), to fetch a result fal sent no payload for.
#[derive(Debug, Default, Deserialize)]
pub struct FalWebhookQuery {
    app: Option<String>,
}

/// Checks fal's signature, then reads the body. A webhook fal did not sign
/// gets a 401 and is not looked at any further (with `FAL_WEBHOOK_VERIFY=log`
/// it is only logged).
async fn verified_webhook(
    fal: &FalAiClient,
    headers: &HeaderMap,
    body: &[u8],
) -> std::result::Result<FluxApiWebhookResponse, Response> {
    if let Err(err) = fal.verify_webhook(headers, body).await {
        if fal.enforces_webhook_signatures() {
            tracing::warn!(error = %err, "rejected a fal webhook");
            return Err((StatusCode::UNAUTHORIZED, "Invalid webhook signature").into_response());
        }
        tracing::error!(error = %err, "accepted a fal webhook that failed the signature check (FAL_WEBHOOK_VERIFY=log)");
    }
    serde_json::from_slice(body).map_err(|err| {
        tracing::warn!(error = %err, "unreadable fal webhook body");
        (StatusCode::BAD_REQUEST, "Invalid webhook body").into_response()
    })
}

/// The output a fal webhook reports, or `None` when the request failed: an
/// error status, or a success without the expected output. When fal sent no
/// payload (it could not send it as JSON), the result is fetched from fal; if
/// that fails the handler answers with an error, so fal tries again later.
async fn webhook_output<T: DeserializeOwned>(
    fal: &FalAiClient,
    webhook: &FluxApiWebhookResponse,
    query: &FalWebhookQuery,
    output_url: impl Fn(T) -> Option<String>,
) -> Result<Option<String>> {
    let found = |url: Option<String>| url.filter(|url| !url.is_empty());
    if matches!(webhook.status, StatusResponse::Error) {
        tracing::warn!(request = %webhook.request_id, error = ?webhook.error, "fal reported a failure");
        return Ok(None);
    }
    if let Some(payload) = &webhook.payload {
        let output = serde_json::from_value::<T>(payload.clone()).ok();
        return Ok(found(output.and_then(output_url)));
    }
    let known = known_queue_apps();
    let Some(app) = query
        .app
        .as_deref()
        .filter(|app| known.iter().any(|k| k == app))
    else {
        tracing::warn!(request = %webhook.request_id, "fal sent no payload and no known app to fetch it from");
        return Ok(None);
    };
    let output = fal.request_result::<T>(app, &webhook.request_id).await?;
    Ok(found(output_url(output)))
}

fn unknown_request(webhook: &FluxApiWebhookResponse) -> Response {
    tracing::warn!(request = %webhook.request_id, "fal webhook for an unknown request");
    (StatusCode::OK, "Unknown request").into_response()
}

fn already_processed() -> Response {
    (StatusCode::OK, "Already processed").into_response()
}
