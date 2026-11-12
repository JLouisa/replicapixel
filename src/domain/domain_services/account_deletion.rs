//! Account deletion: anonymize the user and purge their content.
//!
//! - Deleted: images, videos and training models (database rows and their S3
//!   objects), feature votes, notifications, OAuth sessions, settings, credits.
//! - Kept: payment transactions (accounting / tax records) and feature
//!   requests the user wrote (public product feedback). Both now point at an
//!   anonymized user row.
//! - The user row gets a new `pid`, so every JWT issued before deletion stops
//!   resolving to a user, a placeholder email and name, and a password hash
//!   that can never verify.
//!
//! Not covered here: the Stripe customer object and the LoRA weights stored
//! by fal.ai, which live in those services.
use loco_rs::prelude::*;
use sea_orm::{QueryFilter, TransactionTrait};

use crate::models::_entities::{
    feature_request, feature_vote, images, notification, o_auth2_sessions, training_models,
    user_credits, user_settings, users, videos,
};
use crate::models::UserModel;
use crate::service::aws::s3::{AwsS3, S3Key};

pub struct AccountDeletionService;

impl AccountDeletionService {
    pub async fn delete(ctx: &AppContext, s3: &AwsS3, user: UserModel) -> Result<()> {
        let db = &ctx.db;
        let user_id = user.id;

        // 1. Collect S3 keys before the rows disappear.
        let image_keys = images::Entity::find()
            .filter(images::Column::UserId.eq(user_id))
            .all(db)
            .await?
            .into_iter()
            .map(|i| i.image_s3_key);
        let video_keys = videos::Entity::find()
            .filter(videos::Column::UserId.eq(user_id))
            .all(db)
            .await?
            .into_iter()
            .flat_map(|v| [v.video_s3_key, v.thumbnail_s3_key]);
        let model_keys = training_models::Entity::find()
            .filter(training_models::Column::UserId.eq(user_id))
            .all(db)
            .await?
            .into_iter()
            .map(|m| m.s3_key);
        let keys: Vec<String> = image_keys
            .chain(video_keys)
            .chain(model_keys)
            .filter(|k| !k.is_empty())
            .collect();

        // 2. Database: purge content, anonymize the user. One transaction.
        let txn = db.begin().await?;

        // Undo the user's votes so the public vote counts stay right.
        let votes = feature_vote::Entity::find()
            .filter(feature_vote::Column::UserId.eq(user_id))
            .all(&txn)
            .await?;
        for vote in &votes {
            if let Some(feature) = feature_request::Entity::find_by_id(vote.feature_request_id)
                .one(&txn)
                .await?
            {
                let votes = feature.votes.saturating_sub(1);
                let mut feature = feature.into_active_model();
                feature.votes = ActiveValue::set(votes);
                feature.update(&txn).await?;
            }
        }
        feature_vote::Entity::delete_many()
            .filter(feature_vote::Column::UserId.eq(user_id))
            .exec(&txn)
            .await?;

        images::Entity::delete_many()
            .filter(images::Column::UserId.eq(user_id))
            .exec(&txn)
            .await?;
        videos::Entity::delete_many()
            .filter(videos::Column::UserId.eq(user_id))
            .exec(&txn)
            .await?;
        training_models::Entity::delete_many()
            .filter(training_models::Column::UserId.eq(user_id))
            .exec(&txn)
            .await?;
        notification::Entity::delete_many()
            .filter(notification::Column::UserId.eq(user_id))
            .exec(&txn)
            .await?;
        o_auth2_sessions::Entity::delete_many()
            .filter(o_auth2_sessions::Column::UserId.eq(user_id))
            .exec(&txn)
            .await?;
        user_settings::Entity::delete_many()
            .filter(user_settings::Column::UserId.eq(user_id))
            .exec(&txn)
            .await?;
        user_credits::Entity::delete_many()
            .filter(user_credits::Column::UserId.eq(user_id))
            .exec(&txn)
            .await?;

        let new_pid = Uuid::new_v4();
        let mut anonymized: users::ActiveModel = user.into_active_model();
        anonymized.pid = ActiveValue::set(new_pid);
        anonymized.email = ActiveValue::set(format!("deleted-{new_pid}@deleted.invalid"));
        anonymized.name = ActiveValue::set("Deleted user".to_string());
        // Not a valid password hash, so no password can ever match it.
        anonymized.password = ActiveValue::set("!deleted".to_string());
        anonymized.api_key = ActiveValue::set(format!("deleted-{new_pid}"));
        anonymized.stripe_customer_id = ActiveValue::set(None);
        anonymized.reset_token = ActiveValue::set(None);
        anonymized.reset_sent_at = ActiveValue::set(None);
        anonymized.email_verification_token = ActiveValue::set(None);
        anonymized.email_verification_sent_at = ActiveValue::set(None);
        anonymized.email_verified_at = ActiveValue::set(None);
        anonymized.magic_link_token = ActiveValue::set(None);
        anonymized.magic_link_expiration = ActiveValue::set(None);
        anonymized.picture = ActiveValue::set(None);
        anonymized.update(&txn).await?;

        txn.commit().await?;

        // 3. S3, after the commit: a failed object delete must not resurrect the
        //    account. Failures are logged for manual cleanup.
        for key in keys {
            if let Err(e) = s3.remove_object_s3_key(&S3Key::new(&key)).await {
                tracing::error!("Account deletion: could not delete S3 object {key}: {e:?}");
            }
        }

        tracing::info!("Account {user_id} deleted and anonymized");
        Ok(())
    }
}
