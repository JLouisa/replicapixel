#![allow(clippy::missing_errors_doc)]
#![allow(clippy::unnecessary_struct_initialization)]
#![allow(clippy::unused_async)]
use crate::domain::response::{handle_general_response, handle_general_response_text};
use crate::domain::website::{Website, WebsiteOptions};
use crate::models::_entities::sea_orm_active_enums::Status;
use crate::models::_entities::training_models::{Entity, Model};
use crate::models::join::user_credits_models::load_user_and_one_training_model;
use crate::models::training_models::TrainingFormParam;
use crate::models::users::UserPid;
use crate::models::{TrainingModelEntity, UserCreditEntity, UserCreditModel, UserModel};
use crate::service::aws::s3::{AwsS3, PresignedUrlRequest, PresignedUrlSafe, S3Key};
use crate::service::fal_ai::fal_client::{FalAiClient, FluxLoraTrainingSchema, QueueResponse};
use crate::views;
use axum::{debug_handler, http::StatusCode, response::IntoResponse, Extension, Json};
use loco_rs::prelude::*;

const PRE_SIGNED_EXP_TIME: u64 = 60 * 60 * 3; // 3 hours
const NO_TRAININGS_LEFT: &str = "No model trainings left";

pub mod routes {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Serialize, Deserialize, Clone)]
    pub struct TrainingModelRoutes {
        pub base: String,
        pub check_id_status: String,
        pub upload: String,
    }
    impl TrainingModelRoutes {
        pub fn init() -> Self {
            Self {
                base: String::from(TrainingModel::BASE),
                check_id_status: format!("{}{}", TrainingModel::BASE, TrainingModel::CHECK),
                upload: format!(
                    "{}{}",
                    TrainingModel::BASE,
                    TrainingModel::TRAINING_MODELS_UPLOAD
                ),
            }
        }
    }

    #[derive(Clone, Debug, Serialize)]
    pub struct TrainingModel;
    impl TrainingModel {
        pub const BASE: &'static str = "/api/models";
        pub const CHECK_ID_STATUS: &'static str = "/check/{id}/{status}";
        pub const CHECK: &'static str = "/check";
        pub const TRAINING_COMPLETED_ID: &'static str = "/upload/completed/{id}";
        pub const TRAINING_MODELS_UPLOAD: &'static str = "/upload";
        pub const TRAINING_MODELS_ID: &'static str = "/{id}";
        pub const TRAINING_MODELS: &'static str = "/";
        pub const TRAINING_MODELS_BASE: &'static str = "";
    }
}

// The scaffolded REST handlers (GET/POST /, GET/PUT/PATCH/DELETE /{id}) were
// removed: they had no authentication, so anyone could list, change or delete
// every user's training models. Neither frontend used them.
pub fn routes() -> Routes {
    Routes::new()
        .prefix(routes::TrainingModel::BASE)
        .add(routes::TrainingModel::CHECK_ID_STATUS, get(check_model))
        .add(
            routes::TrainingModel::TRAINING_MODELS_UPLOAD,
            post(upload_training),
        )
        .add(
            routes::TrainingModel::TRAINING_COMPLETED_ID,
            patch(upload_training_completed),
        )
}

async fn load_item(ctx: &AppContext, id: i32) -> Result<Model> {
    let item = Entity::find_by_id(id).one(&ctx.db).await?;
    item.ok_or_else(|| Error::NotFound)
}

#[debug_handler]
pub async fn upload_training(
    auth: auth::JWT,
    State(ctx): State<AppContext>,
    Extension(s3_client): Extension<AwsS3>,
    Json(mut params): Json<TrainingFormParam>,
) -> Result<impl IntoResponse> {
    params.sanitize();

    let user = UserModel::find_by_pid(&ctx.db, &auth.claims.pid).await?;

    // Turn the user away before the upload if they have no training left. The
    // training itself is taken when the model is sent to fal.
    let credits = UserCreditModel::find_by_user_id(&ctx.db, user.id).await?;
    if credits.model_amount < 1 {
        return Err(Error::BadRequest(NO_TRAININGS_LEFT.to_string()));
    }

    //1. Generate Pre-Signed URL
    let pre_url_request = PresignedUrlRequest::from(&params);
    let (pre_url, s3_key) = s3_client
        .presigned_save_url(&user.pid, &pre_url_request, None)
        .await?;

    //2. Create and save Training Model in Database
    let _ = params.from_form(&user, &s3_key).save(&ctx.db).await?;

    //3. Create Pre-Signed URL
    let pre_sign_response = PresignedUrlSafe::from_request(pre_url_request, pre_url);

    Ok(handle_general_response(
        StatusCode::OK,
        Some(pre_sign_response),
        Some("PreSign Successfully".to_string()),
    )
    .into_response())
}

#[debug_handler]
pub async fn upload_training_completed(
    auth: auth::JWT,
    Path(training_model_pid): Path<Uuid>,
    Extension(s3_client): Extension<AwsS3>,
    Extension(fal_ai_client): Extension<FalAiClient>,
    State(ctx): State<AppContext>,
) -> Result<Response> {
    let user_pid = UserPid::new(&auth.claims.pid);
    let (user, train) =
        load_user_and_one_training_model(&ctx.db, &user_pid, training_model_pid).await?;

    //1. Check if file exists
    let s3_key = S3Key::new(&train.s3_key);
    let exists = s3_client.check_object_exists(&s3_key).await?;
    if !exists {
        return Ok((StatusCode::NOT_FOUND, "Model not found").into_response());
    }

    //2. Claim the model and take one training from the user, together. Both
    //   are conditional updates, so a second request for the same model (a
    //   double click, a retry) cannot start a second paid training.
    let txn = ctx.db.begin().await?;
    let Some(claimed) = TrainingModelEntity::claim_for_training(&txn, train.id).await? else {
        txn.rollback().await?;
        return Ok(handle_general_response_text(
            StatusCode::OK,
            None,
            Some("This model was already sent for training".into()),
        )
        .into_response());
    };
    if UserCreditEntity::spend_model_training(&txn, user.id)
        .await?
        .is_none()
    {
        txn.rollback().await?;
        return Err(Error::BadRequest(NO_TRAININGS_LEFT.to_string()));
    }
    txn.commit().await?;

    //3. Send the training to fal, with no database transaction open. If fal
    //   does not take it, the model goes back to Pending and the user gets the
    //   training back, so they can try again.
    let sent = async {
        let pre_url = s3_client
            .get_object_pre(&s3_key, Some(PRE_SIGNED_EXP_TIME))
            .await?;
        let train_schema = FluxLoraTrainingSchema::from_training(&claimed, pre_url);
        let queued = fal_ai_client
            .send_queue_webhook_all::<FluxLoraTrainingSchema, QueueResponse>(&train_schema)
            .await?;
        Ok::<_, Error>(queued)
    }
    .await;
    let queued = match sent {
        Ok(queued) => queued,
        Err(err) => {
            give_training_back(&ctx, claimed.id, user.id).await;
            return Err(err);
        }
    };

    //4. Save the fal request, which the training webhook looks the model up by.
    claimed.update_model_to_training(&ctx.db, &queued).await?;

    Ok(
        handle_general_response_text(StatusCode::OK, None, Some("Successfully saved".into()))
            .into_response(),
    )
}

/// Puts a claimed model back to Pending and gives the user their training
/// back, after fal did not take it. Logs instead of failing: the caller is
/// already returning the original error.
async fn give_training_back(ctx: &AppContext, training_model_id: i32, user_id: i32) {
    let result = async {
        let txn = ctx.db.begin().await?;
        TrainingModelEntity::release_training_claim(&txn, training_model_id).await?;
        UserCreditEntity::add_credits(&txn, user_id, 0, 1).await?;
        txn.commit().await?;
        Ok::<_, Error>(())
    }
    .await;
    if let Err(err) = result {
        tracing::error!(
            training_model_id,
            user_id,
            error = %err,
            "could not give the training back after fal did not take it; fix by hand"
        );
    }
}

#[debug_handler]
pub async fn check_model(
    auth: auth::JWT,
    Path((id, status)): Path<(i32, Status)>,
    State(ctx): State<AppContext>,
    Extension(website): Extension<Website>,
    ViewEngine(v): ViewEngine<TeraView>,
) -> Result<Response> {
    // Previously unauthenticated: any model could be read by its numeric id.
    let user = UserModel::find_by_pid(&ctx.db, &auth.claims.pid).await?;
    let model = load_item(&ctx, id).await?;
    if model.user_id != user.id {
        return Err(Error::NotFound);
    }
    // Check if status matches
    if status == model.training_status {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let website_options = WebsiteOptions::new()
        .website(&website)
        .training_model(model.into())
        .build();
    views::training_models::training_models_update(v, &website_options)
}
