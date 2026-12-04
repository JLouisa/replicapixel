use crate::{
    controllers::images::ImageGenerationTrait,
    domain::domain_services::video_generation::VideoProcessingError,
    models::{
        images::ImageNewList, TrainingModelModel, UserCreditEntity, UserCreditModel, UserModel,
    },
    service::fal_ai::fal_client::{FalAiClient, FalAiClientError},
};
use loco_rs::prelude::*;
use sea_orm::{DbErr, TransactionTrait};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MediaGenerationError {
    #[error("Unauthorized access to training model")]
    Unauthorized,
    #[error("Not enough credits")]
    InsufficientCredits,
    #[error("The image service did not accept the request; no credits were charged")]
    NothingAccepted,
    #[error("Videos can be widescreen (16:9) or portrait (9:16)")]
    UnsupportedVideoFormat,
    #[error("Training model not found")]
    ModelNotFound,
    #[error("User not found")]
    UserNotFound,
    #[error("User not found")]
    UserCreditsNotFound,
    #[error("Database error: {0}")]
    DatabaseError(#[from] DbErr),
    #[error("Database error: {0}")]
    ModelError(#[from] ModelError),
    #[error("Configuration error: {0}")]
    ConfigError(String),
    #[error("Failed to update credits: {0}")]
    CreditUpdateError(String),
    #[error("Fal AI client error: {0}")]
    FalAiClientErr(#[from] FalAiClientError),
    #[error("Video Processing error: {0}")]
    VideoProcessingError(#[from] VideoProcessingError),
}

pub struct ImageGenerationService;

impl ImageGenerationService {
    pub async fn generate(
        ctx: &AppContext,
        fal_ai_client: &FalAiClient,
        request: impl ImageGenerationTrait,
        user: &UserModel,
        training_model: &Option<TrainingModelModel>,
    ) -> Result<(UserCreditModel, ImageNewList), MediaGenerationError> {
        let cost = request.cost();
        let images = request.process(training_model, user);

        // 1. Take the credits first, in one conditional update, so two requests
        //    at the same time cannot both spend the same credits.
        let mut credits = UserCreditEntity::spend_credits(&ctx.db, user.id, cost)
            .await?
            .ok_or(MediaGenerationError::InsufficientCredits)?;

        // 2. Send the images to fal. No database transaction is open here: the
        //    requests take seconds, and a transaction would hold a connection
        //    for all that time.
        let accepted = fal_ai_client.send_images(&images).await;
        if accepted.is_empty() {
            refund_after_failure(ctx, user.id, cost, 0).await;
            return Err(MediaGenerationError::NothingAccepted);
        }

        // 3. Save the accepted images, and give back the credits of the ones fal
        //    did not accept, in one transaction.
        let refund = images.cost_of_missing_from(&accepted);
        match save_accepted(ctx, user.id, &accepted, refund).await {
            Ok(Some(after_refund)) => credits = after_refund,
            Ok(None) => {}
            Err(err) => {
                // fal is generating these images, but without saved rows the
                // user would never see them: give back everything they paid.
                refund_after_failure(ctx, user.id, cost, 0).await;
                return Err(err);
            }
        }
        Ok((credits, accepted))
    }
}

/// Saves the images fal accepted and refunds `refund` credits, together.
/// Returns the credits after the refund, if there was one.
async fn save_accepted(
    ctx: &AppContext,
    user_id: i32,
    accepted: &ImageNewList,
    refund: i32,
) -> Result<Option<UserCreditModel>, MediaGenerationError> {
    let txn = ctx.db.begin().await?;
    accepted.save_all(&txn).await?;
    let after_refund = if refund > 0 {
        Some(UserCreditEntity::add_credits(&txn, user_id, refund, 0).await?)
    } else {
        None
    };
    txn.commit().await?;
    Ok(after_refund)
}

/// Gives back what a failed generation took. Logs instead of failing, since
/// the caller is already returning the original error: an unrefunded amount
/// shows up in the logs so it can be put back by hand.
pub(crate) async fn refund_after_failure(
    ctx: &AppContext,
    user_id: i32,
    credits: i32,
    model_trainings: i32,
) {
    if let Err(err) =
        UserCreditEntity::add_credits(&ctx.db, user_id, credits, model_trainings).await
    {
        tracing::error!(
            user_id,
            credits,
            model_trainings,
            error = %err,
            "could not refund after a failed generation; put these back by hand"
        );
    }
}
