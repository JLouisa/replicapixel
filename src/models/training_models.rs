pub use super::_entities::training_models::{ActiveModel, Entity, Model};
use super::{
    _entities::{
        sea_orm_active_enums::{BasedOn, Ethnicity, EyeColor, ImageFormat, Sex, Status},
        training_models,
    },
    TrainingModelActiveModel, UserModel,
};
use derive_more::{AsRef, Constructor};
use sea_orm::{entity::prelude::*, Condition, QueryOrder};
use serde::{Deserialize, Serialize};
pub type TrainingModels = Entity;

use crate::service::aws::s3::S3Key;
use crate::service::fal_ai::fal_client::{FluxQueueResponse, QueueResponse};
use loco_rs::prelude::*;

fn default_as_true() -> bool {
    true
}
fn default_steps() -> i32 {
    2000
}

#[derive(Clone, Debug, Deserialize)]
pub struct TrainingFormParam {
    #[serde(default = "Uuid::new_v4", skip_deserializing)]
    pub pid: Uuid,
    pub name: String,
    pub sex: Sex,
    pub age: i16,
    pub eye_color: EyeColor,
    pub bald: bool,
    pub ethnicity: Ethnicity,
    pub based_on: bool,
    pub file_type: ImageFormat,
    #[serde(default = "cuid2::slug", skip_deserializing)]
    pub slug: String,
    pub training_images: Option<serde_json::Value>,
    pub consent: bool,
}
impl TrainingFormParam {
    fn normalize(text: &str) -> String {
        text.replace(['\'', '"'], "’")
            .chars()
            .filter(|c| !c.is_control())
            .collect()
    }
    pub fn sanitize(&mut self) {
        self.name = Self::normalize(self.name.as_str());
    }
    pub fn from_form(&self, user: &UserModel, s3_key: &S3Key) -> TrainingForm {
        let tw = format!("{}-{}", &self.name, &self.slug);
        TrainingForm {
            pid: self.pid,
            user_id: user.id,
            name: self.name.clone(),
            sex: self.sex,
            age: self.age,
            eye_color: self.eye_color,
            bald: self.bald,
            s3_key: s3_key.as_ref().to_owned(),
            based_on: match self.based_on {
                true => BasedOn::RealPerson,
                false => BasedOn::CreateInfluencerAI,
            },
            ethnicity: self.ethnicity,
            trigger_word: tw,
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct TrainingForm {
    pub pid: Uuid,
    pub user_id: i32,
    pub name: String,
    pub sex: Sex,
    pub age: i16,
    pub eye_color: EyeColor,
    pub bald: bool,
    #[serde(default = "default_steps")]
    pub steps: i32,
    #[serde(default = "default_as_true")]
    pub create_mask: bool,
    #[serde(default)]
    pub is_style: bool,
    pub based_on: BasedOn,
    pub ethnicity: Ethnicity,
    pub trigger_word: String,
    pub s3_key: String,
    #[serde(default)]
    pub training_status: Status,
    #[serde(default)]
    pub is_verified: bool,
    pub fal_ai_request_id: Option<String>,
    pub tensor_path: Option<String>,
    pub thumbnail: Option<String>,
    pub training_images: Option<serde_json::Value>,
}

impl TrainingForm {
    pub fn update(&self, item: &mut TrainingModelActiveModel) {
        item.pid = Set(self.pid.clone());
        item.name = Set(self.name.clone());
        item.sex = Set(self.sex.clone());
        item.age = Set(self.age.clone() as i32);
        item.eye_color = Set(self.eye_color.clone());
        item.bald = Set(self.bald.clone());
        item.steps = Set(self.steps.clone());
        item.create_mask = Set(self.create_mask.clone());
        item.is_style = Set(self.is_style.clone());
        item.ethnicity = Set(self.ethnicity.clone());
        item.based_on = Set(self.based_on.clone());
        item.is_verified = Set(self.is_verified.clone());
        item.fal_ai_request_id = Set(self.fal_ai_request_id.clone());
        item.training_status = Set(self.training_status.clone());
        item.s3_key = Set(self.s3_key.clone());
        item.trigger_word = Set(self.trigger_word.clone());
        item.tensor_path = Set(self.tensor_path.clone());
        item.thumbnail = Set(self.thumbnail.clone());
        item.training_images = Set(self.training_images.clone());
    }
    pub async fn save(self, db: &impl ConnectionTrait) -> ModelResult<Model> {
        let item = training_models::ActiveModel {
            pid: ActiveValue::set(self.pid.clone()),
            name: ActiveValue::set(self.name.clone()),
            age: ActiveValue::set(self.age.clone() as i32),
            user_id: ActiveValue::set(self.user_id.clone()),
            sex: ActiveValue::set(self.sex.clone()),
            based_on: ActiveValue::set(self.based_on.clone()),
            ethnicity: ActiveValue::set(self.ethnicity.clone()),
            eye_color: ActiveValue::set(self.eye_color.clone()),
            bald: ActiveValue::set(self.bald.clone()),
            trigger_word: ActiveValue::set(self.trigger_word.clone()),
            tensor_path: ActiveValue::set(self.tensor_path.clone()),
            thumbnail: ActiveValue::set(self.thumbnail.clone()),
            training_status: ActiveValue::set(self.training_status.clone()),
            training_images: ActiveValue::set(self.training_images.clone()),
            fal_ai_request_id: ActiveValue::set(self.fal_ai_request_id.clone()),
            s3_key: ActiveValue::set(self.s3_key.clone()),
            steps: ActiveValue::set(self.steps.clone()),
            create_mask: ActiveValue::set(self.create_mask.clone()),
            is_style: ActiveValue::set(self.is_style.clone()),
            is_verified: ActiveValue::set(self.is_verified.clone()),
            ..Default::default()
        };
        let item = item.insert(db).await?;
        Ok(item)
    }
}

#[derive(Clone, Serialize, Debug, Constructor, Default, AsRef)]
pub struct TrainingModelList(Vec<Model>);
impl TrainingModelList {
    pub fn into_inner(self) -> Vec<Model> {
        self.0
    }
    pub fn empty() -> Self {
        Self(Vec::new())
    }
}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        if !insert && self.updated_at.is_unchanged() {
            let mut this = self;
            this.updated_at = sea_orm::ActiveValue::Set(chrono::Utc::now().into());
            Ok(this)
        } else {
            Ok(self)
        }
    }
}

// implement your read-oriented logic here
impl Model {
    pub async fn find_by_id(db: &DatabaseConnection, id: i32) -> ModelResult<Self> {
        let training = training_models::Entity::find()
            .filter(
                model::query::condition()
                    .eq(training_models::Column::Id, id.clone())
                    .build(),
            )
            .one(db)
            .await?;
        training.ok_or_else(|| ModelError::EntityNotFound)
    }

    pub async fn find_all_by_user_id(
        db: &DatabaseConnection,
        user_id: i32,
    ) -> ModelResult<Vec<Model>> {
        let training = training_models::Entity::find()
            .filter(training_models::Column::UserId.eq(user_id))
            .order_by_desc(training_models::Column::CreatedAt)
            .all(db)
            .await?;
        Ok(training)
    }

    pub async fn find_all_completed_by_user_id(
        db: &DatabaseConnection,
        user_id: i32,
    ) -> ModelResult<Vec<Model>> {
        let training = training_models::Entity::find()
            .filter(training_models::Column::UserId.eq(user_id))
            .filter(training_models::Column::TrainingStatus.eq(Status::Completed)) //? Bugged. Map lowercase in Prisma to fix
            .order_by_desc(training_models::Column::CreatedAt)
            .all(db)
            .await?;
        Ok(training)
    }

    pub async fn find_by_pid(db: &DatabaseConnection, pid: &Uuid) -> ModelResult<Self> {
        let training = training_models::Entity::find()
            .filter(
                model::query::condition()
                    .eq(training_models::Column::Pid, pid.clone())
                    .build(),
            )
            .one(db)
            .await?;
        training.ok_or_else(|| ModelError::EntityNotFound)
    }
    pub async fn find_by_pid_opt(db: &DatabaseConnection, pid: &Uuid) -> ModelResult<Option<Self>> {
        let training = training_models::Entity::find()
            .filter(
                model::query::condition()
                    .eq(training_models::Column::Pid, pid.clone())
                    .build(),
            )
            .one(db)
            .await?;
        Ok(training)
    }

    pub async fn find_by_request_id(
        db: &DatabaseConnection,
        request_id: &str,
    ) -> ModelResult<Self> {
        let condition =
            Condition::all().add(training_models::Column::FalAiRequestId.eq(request_id.to_owned()));
        let training = Entity::find().filter(condition).one(db).await?;
        training.ok_or_else(|| ModelError::EntityNotFound)
    }

    pub async fn upload_completed(self, db: &impl ConnectionTrait) -> ModelResult<Model> {
        let mut new = ActiveModel::from(self);
        new.updated_at = ActiveValue::Set(chrono::Utc::now().into());
        new.is_verified = ActiveValue::Set(true);
        Ok(new.update(db).await?)
    }

    pub async fn update_model_to_training(
        self,
        db: &impl ConnectionTrait,
        fal: &QueueResponse,
    ) -> ModelResult<Model> {
        let mut new = ActiveModel::from(self);
        new.fal_ai_request_id = ActiveValue::Set(Some(fal.request_id.clone()));
        new.training_status = ActiveValue::Set(Status::Training);
        Ok(new.update(db).await?)
    }
}

// implement your write-oriented logic here
impl ActiveModel {
    pub async fn save(db: &DatabaseConnection, params: &TrainingForm) -> ModelResult<Self> {
        let item = training_models::ActiveModel {
            pid: ActiveValue::set(params.pid.clone()),
            name: ActiveValue::set(params.name.clone()),
            age: ActiveValue::set(params.age.clone() as i32),
            user_id: ActiveValue::set(params.user_id.clone()),
            sex: ActiveValue::set(params.sex.clone()),
            based_on: ActiveValue::set(params.based_on.clone()),
            ethnicity: ActiveValue::set(params.ethnicity.clone()),
            eye_color: ActiveValue::set(params.eye_color.clone()),
            bald: ActiveValue::set(params.bald.clone()),
            trigger_word: ActiveValue::set(params.trigger_word.clone()),
            tensor_path: ActiveValue::set(params.tensor_path.clone()),
            thumbnail: ActiveValue::set(params.thumbnail.clone()),
            training_status: ActiveValue::set(params.training_status.clone()),
            training_images: ActiveValue::set(params.training_images.clone()),
            fal_ai_request_id: ActiveValue::set(params.fal_ai_request_id.clone()),
            s3_key: ActiveValue::set(params.s3_key.clone()),
            steps: ActiveValue::set(params.steps.clone()),
            create_mask: ActiveValue::set(params.create_mask.clone()),
            is_style: ActiveValue::set(params.is_style.clone()),
            is_verified: ActiveValue::set(params.is_verified.clone()),
            ..Default::default()
        };

        let item = item.insert(db).await?;

        Ok(item.into())
    }

    pub async fn upload_completed(mut self, db: &DatabaseConnection) -> ModelResult<Model> {
        self.is_verified = ActiveValue::Set(true);
        Ok(self.update(db).await?)
    }

    pub async fn update_with_fal_ai_response(
        mut self,
        db: &DatabaseConnection,
        fal: &FluxQueueResponse,
    ) -> ModelResult<Model> {
        self.fal_ai_request_id = ActiveValue::Set(Some(fal.request_id.clone()));
        self.training_status = ActiveValue::Set(Status::Training);
        Ok(self.update(db).await?)
    }

    pub async fn update_with_fal_ai_webhook_training_response(
        mut self,
        db: &DatabaseConnection,
        fal: &QueueResponse,
    ) -> ModelResult<Model> {
        self.fal_ai_request_id = ActiveValue::Set(Some(fal.request_id.clone()));
        self.training_status = ActiveValue::Set(Status::Training);
        Ok(self.update(db).await?)
    }
    pub async fn update_model_to_training(
        mut self,
        db: &DatabaseConnection,
        fal: &QueueResponse,
    ) -> ModelResult<Model> {
        self.fal_ai_request_id = ActiveValue::Set(Some(fal.request_id.clone()));
        self.training_status = ActiveValue::Set(Status::Training);
        Ok(self.update(db).await?)
    }

    pub async fn update_fal_ai_training_webhook(
        mut self,
        db: &DatabaseConnection,
        tensor_path: Option<String>,
        status: Status,
    ) -> ModelResult<Model> {
        self.tensor_path = ActiveValue::Set(tensor_path);
        self.training_status = ActiveValue::Set(status);
        Ok(self.update(db).await?)
    }

    pub async fn update_failed_fal_ai_training_webhook(
        mut self,
        db: &impl ConnectionTrait,
    ) -> ModelResult<Model> {
        self.tensor_path = ActiveValue::Set(None);
        self.training_status = ActiveValue::Set(Status::Failed);
        Ok(self.update(db).await?)
    }
}
// implement your custom finders, selectors oriented logic here
impl Entity {
    /// Marks an uploaded model that was never sent to fal as Training, in one
    /// conditional update. `None` when it is no longer Pending or already has a
    /// fal request: a second request for the same model (a double click, a
    /// retry) must not start a second paid training.
    pub async fn claim_for_training(
        db: &impl ConnectionTrait,
        id: i32,
    ) -> ModelResult<Option<Model>> {
        let claim = ActiveModel {
            id: ActiveValue::Unchanged(id),
            training_status: ActiveValue::Set(Status::Training),
            is_verified: ActiveValue::Set(true),
            updated_at: ActiveValue::Set(chrono::Utc::now().into()),
            ..Default::default()
        };
        match Entity::update(claim)
            .filter(training_models::Column::TrainingStatus.eq(Status::Pending))
            .filter(training_models::Column::FalAiRequestId.is_null())
            .exec(db)
            .await
        {
            Ok(model) => Ok(Some(model)),
            Err(DbErr::RecordNotUpdated) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Records the outcome of fal's training webhook: the LoRA file (status
    /// Completed) or `None` for a failure. Only a model no webhook has settled
    /// yet changes, in one conditional update, so `None` back means another
    /// delivery of the same webhook got there first.
    pub async fn settle_from_webhook(
        db: &impl ConnectionTrait,
        id: i32,
        lora: Option<String>,
    ) -> ModelResult<Option<Model>> {
        let status = if lora.is_some() {
            Status::Completed
        } else {
            Status::Failed
        };
        let settle = ActiveModel {
            id: ActiveValue::Unchanged(id),
            training_status: ActiveValue::Set(status),
            tensor_path: ActiveValue::Set(lora),
            updated_at: ActiveValue::Set(chrono::Utc::now().into()),
            ..Default::default()
        };
        match Entity::update(settle)
            .filter(training_models::Column::TrainingStatus.ne(Status::Completed))
            .filter(training_models::Column::TrainingStatus.ne(Status::Failed))
            .exec(db)
            .await
        {
            Ok(model) => Ok(Some(model)),
            Err(DbErr::RecordNotUpdated) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Undoes `claim_for_training` when the model never reached fal, so the
    /// user can try again.
    pub async fn release_training_claim(db: &impl ConnectionTrait, id: i32) -> ModelResult<()> {
        let release = ActiveModel {
            id: ActiveValue::Unchanged(id),
            training_status: ActiveValue::Set(Status::Pending),
            updated_at: ActiveValue::Set(chrono::Utc::now().into()),
            ..Default::default()
        };
        match Entity::update(release)
            .filter(training_models::Column::FalAiRequestId.is_null())
            .exec(db)
            .await
        {
            Ok(_) | Err(DbErr::RecordNotUpdated) => Ok(()),
            Err(err) => Err(err.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::test_db;
    use futures::future::join_all;

    async fn set_state(db: &DatabaseConnection, id: i32, status: Status, request_id: Option<&str>) {
        ActiveModel {
            id: ActiveValue::Unchanged(id),
            training_status: ActiveValue::Set(status),
            fal_ai_request_id: ActiveValue::Set(request_id.map(str::to_string)),
            ..Default::default()
        }
        .update(db)
        .await
        .unwrap();
    }

    async fn status(db: &DatabaseConnection, id: i32) -> Status {
        Entity::find_by_id(id)
            .one(db)
            .await
            .unwrap()
            .unwrap()
            .training_status
    }

    #[tokio::test]
    #[ignore = "needs TEST_DATABASE_URL, see models::test_db"]
    #[serial_test::serial(database)]
    async fn only_one_of_many_simultaneous_claims_wins() {
        let db = test_db::connect().await;
        let model = Entity::find()
            .one(&db)
            .await
            .unwrap()
            .expect("a TrainingModels row");
        // An uploaded model that was never sent to fal.
        set_state(&db, model.id, Status::Pending, None).await;

        let claims = join_all((0..10).map(|_| Entity::claim_for_training(&db, model.id))).await;
        let won = claims.iter().filter(|c| matches!(c, Ok(Some(_)))).count();
        let errors = claims.iter().filter(|c| c.is_err()).count();
        Entity::release_training_claim(&db, model.id).await.unwrap();
        let after_release = status(&db, model.id).await;
        let reclaimed = Entity::claim_for_training(&db, model.id).await.unwrap();

        // Once fal has the training, the model can be neither claimed nor released.
        set_state(&db, model.id, Status::Training, Some("fal-request")).await;
        let claim_after_sent = Entity::claim_for_training(&db, model.id).await.unwrap();
        Entity::release_training_claim(&db, model.id).await.unwrap();
        let after_sent = status(&db, model.id).await;

        model
            .clone()
            .into_active_model()
            .reset_all()
            .update(&db)
            .await
            .unwrap();

        assert_eq!(
            (won, errors),
            (1, 0),
            "exactly one claim wins, the rest are refused"
        );
        assert_eq!(after_release, Status::Pending);
        assert!(reclaimed.is_some(), "a released model can be claimed again");
        assert!(claim_after_sent.is_none());
        assert_eq!(after_sent, Status::Training);
    }

    #[tokio::test]
    #[ignore = "needs TEST_DATABASE_URL, see models::test_db"]
    #[serial_test::serial(database)]
    async fn only_one_of_many_simultaneous_webhooks_settles_a_training() {
        let db = test_db::connect().await;
        let model = Entity::find()
            .one(&db)
            .await
            .unwrap()
            .expect("a TrainingModels row");
        set_state(&db, model.id, Status::Training, Some("fal-request")).await;

        let failures =
            join_all((0..10).map(|_| Entity::settle_from_webhook(&db, model.id, None))).await;
        let late_success = Entity::settle_from_webhook(&db, model.id, Some("lora".into()))
            .await
            .unwrap();
        let after = status(&db, model.id).await;

        model
            .clone()
            .into_active_model()
            .reset_all()
            .update(&db)
            .await
            .unwrap();

        let settled = failures.iter().filter(|r| matches!(r, Ok(Some(_)))).count();
        let errors = failures.iter().filter(|r| r.is_err()).count();
        assert_eq!(
            (settled, errors),
            (1, 0),
            "one delivery settles it, so one refund"
        );
        assert!(
            late_success.is_none(),
            "a settled model does not change again"
        );
        assert_eq!(after, Status::Failed);
    }
}
