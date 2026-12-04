use crate::controllers::images::InfiniteLoadingParams;
use crate::models::user_credits::CostCreditsTrait;
use crate::service::aws::s3::S3Key;
use crate::service::fal_ai::fal_client::{FalModel, Lora};

pub use super::ImageModel;
use super::TrainingModelModel;

use super::_entities::images;
pub use super::_entities::images::{ActiveModel, Entity, Model};
use super::_entities::sea_orm_active_enums::{ImageFormat, ImageSize, Status};
use derive_more::{AsRef, Constructor};
use sea_orm::entity::prelude::*;
use sea_orm::{
    ColumnTrait, Condition, DatabaseConnection, DatabaseTransaction, EntityTrait, QueryFilter,
    QueryOrder, QuerySelect,
};
use serde::{Deserialize, Serialize};
pub type Images = Entity;
use loco_rs::prelude::*;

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

impl CostCreditsTrait for Model {
    fn cost(&self) -> i32 {
        self.image_cost
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Default)]
pub struct ImageNew {
    pub pid: Uuid,
    pub user_id: i32,
    pub training_model_id: Option<i32>,
    pub user_prompt: UserPrompt,
    pub sys_prompt: SysPrompt,
    pub alt: AltText,
    pub image_cost: i32,
    pub num_inference_steps: i32,
    pub content_type: ImageFormat,
    pub status: Status,
    pub image_size: ImageSize,
    pub is_favorite: bool,
    pub loras: Vec<Lora>,
    pub fal_ai_request_id: Option<String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub image_s3_key: S3Key,
    pub image_url_fal: Option<String>,
    pub pack_id: Option<i32>,
    pub deleted_at: Option<DateTimeWithTimeZone>,
    pub model: FalModel,
}
impl ImageNew {
    pub fn update(&self, item: &mut ActiveModel) {
        item.pid = Set(self.pid.clone());
        item.user_id = Set(self.user_id.clone());
        item.training_model_id = Set(self.training_model_id.clone());
        item.user_prompt = Set(self.user_prompt.as_ref().to_owned());
        item.sys_prompt = Set(self.sys_prompt.as_ref().to_owned());
        item.alt = Set(self.alt.as_ref().to_owned());
        item.pack_id = Set(self.pack_id.clone());
        item.image_cost = Set(self.image_cost);
        item.num_inference_steps = Set(self.num_inference_steps.clone());
        item.content_type = Set(self.content_type.clone());
        item.status = Set(self.status);
        item.image_size = Set(self.image_size);
        item.fal_ai_request_id = Set(self.fal_ai_request_id.clone());
        item.width = Set(self.width.clone());
        item.height = Set(self.height.clone());
        item.image_url_fal = Set(self.image_url_fal.clone());
        item.image_s3_key = Set(self.image_s3_key.as_ref().to_string());
        item.is_favorite = Set(self.is_favorite);
        item.deleted_at = Set(self.deleted_at.clone());
    }
}

#[derive(Clone, Debug, Constructor, AsRef)]
pub struct ImageNewList(Vec<ImageNew>);
impl ImageNewList {
    pub fn into_inner(self) -> Vec<ImageNew> {
        self.0
    }
    pub fn amount(&self) -> i32 {
        self.0.len() as i32
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Total cost of the images in this list that `other` does not have (by pid).
    pub fn cost_of_missing_from(&self, other: &ImageNewList) -> i32 {
        self.0
            .iter()
            .filter(|image| !other.0.iter().any(|kept| kept.pid == image.pid))
            .map(|image| image.image_cost)
            .sum()
    }
    pub async fn save_all(&self, txn: &DatabaseTransaction) -> Result<(), DbErr> {
        let models: Vec<ActiveModel> = self
            .clone()
            .into_inner()
            .iter()
            .map(|img| {
                let mut item = ActiveModel {
                    ..Default::default()
                };
                img.update(&mut item);
                item
            })
            .collect();
        Entity::insert_many(models).exec(txn).await?;
        Ok(())
    }
}
impl From<Vec<ImageNew>> for ImageNewList {
    fn from(list: Vec<ImageNew>) -> Self {
        Self::new(list)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, AsRef, PartialEq)]
pub struct UserPrompt(String);
impl UserPrompt {
    pub fn new<K: Into<String>>(key: K) -> Self {
        Self(key.into())
    }
    pub fn into_inner(self) -> String {
        self.0
    }
}
impl Default for UserPrompt {
    fn default() -> Self {
        Self("Enter your prompt here...".to_string()) // More user-friendly than empty
    }
}
impl UserPrompt {
    pub fn formatted_prompt(&self, training_model: &TrainingModelModel) -> SysPrompt {
        let sys_prompt = format!(
            "{} {}. {} is a {} {} {} with {} eyes, aged {}. {}.",
            training_model.trigger_word,
            self.0,
            training_model.trigger_word,
            training_model.ethnicity,
            training_model.sex,
            if training_model.bald {
                "who is bald"
            } else {
                ""
            },
            training_model.eye_color,
            training_model.age,
            training_model.based_on.to_string()
        );
        SysPrompt(sys_prompt)
    }
    pub fn formatted_prompt_lean(&self, training_model: &TrainingModelModel) -> SysPrompt {
        let sys_prompt = format!("{} {}", training_model.trigger_word, self.0,);
        SysPrompt(sys_prompt)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, AsRef, PartialEq)]
pub struct SysPrompt(String);
impl SysPrompt {
    pub fn new<K: Into<String>>(key: K) -> Self {
        Self(key.into())
    }
    pub fn into_inner(self) -> String {
        self.0
    }
}
impl Default for SysPrompt {
    fn default() -> Self {
        Self("Enter the system prompt here...".to_string()) // More user-friendly than empty
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, AsRef, PartialEq)]
pub struct AltText(String);
impl AltText {
    pub fn new<K: Into<String>>(key: K) -> Self {
        Self(key.into())
    }
    pub fn into_inner(self) -> String {
        self.0
    }
    pub fn truncate_with_ellipsis(text: &str) -> Self {
        let max_len: usize = 15;
        let text = if text.chars().count() > max_len {
            let truncated: String = text.chars().take(max_len).collect();
            format!("{}...", truncated)
        } else {
            text.to_string()
        };
        Self::new(text)
    }
}
impl Default for AltText {
    fn default() -> Self {
        Self("Enter the alt text here...".to_string()) // More user-friendly than empty
    }
}
impl From<UserPrompt> for AltText {
    fn from(value: UserPrompt) -> Self {
        Self::truncate_with_ellipsis(value.as_ref())
    }
}
impl From<&UserPrompt> for AltText {
    fn from(value: &UserPrompt) -> Self {
        Self::truncate_with_ellipsis(value.as_ref())
    }
}

#[derive(Clone, Debug, Constructor, AsRef)]
pub struct ImagesModelList(Vec<Model>);
impl ImagesModelList {
    pub fn into_inner(self) -> Vec<Model> {
        self.0
    }
    pub fn empty() -> Self {
        Self(Vec::new())
    }
}

// implement your write-oriented logic here
impl ActiveModel {
    pub async fn save(db: &DatabaseConnection, img: &ImageModel) -> ModelResult<Self> {
        let item = ActiveModel {
            pid: ActiveValue::set(img.pid.clone()),
            user_id: ActiveValue::set(img.user_id.clone()),
            training_model_id: ActiveValue::set(img.training_model_id.clone()),
            pack_id: ActiveValue::set(img.pack_id.clone()),
            user_prompt: ActiveValue::set(img.user_prompt.clone()),
            sys_prompt: ActiveValue::set(img.sys_prompt.clone()),
            alt: ActiveValue::set(img.alt.clone()),
            image_cost: ActiveValue::set(img.image_cost.clone()),
            num_inference_steps: ActiveValue::set(img.num_inference_steps.clone()),
            content_type: ActiveValue::set(img.content_type),
            status: ActiveValue::set(img.status),
            image_size: ActiveValue::set(img.image_size),
            fal_ai_request_id: ActiveValue::set(img.fal_ai_request_id.clone()),
            width: ActiveValue::set(img.width.clone()),
            height: ActiveValue::set(img.height.clone()),
            image_url_fal: ActiveValue::set(img.image_url_fal.clone()),
            image_s3_key: ActiveValue::set(img.image_s3_key.clone()),
            is_favorite: ActiveValue::set(img.is_favorite),
            ..Default::default()
        };

        let item = item.insert(db).await?;

        Ok(item.into())
    }
}

// implement your read-oriented logic here
impl Model {
    pub async fn get_next_20_images_after(
        db: &DatabaseConnection,
        user_id: i32,
        anchor_image_pid: &Uuid,
        num: u64,
        params: InfiniteLoadingParams,
    ) -> ModelResult<Vec<Self>> {
        // Fetch the anchor image first (optional, if needed)
        let anchor_image = Entity::find()
            .filter(images::Column::UserId.eq(user_id))
            .filter(images::Column::Pid.eq(anchor_image_pid.clone()))
            .one(db)
            .await?;

        if let Some(anchor) = anchor_image {
            let mut query = Entity::find()
                .filter(images::Column::UserId.eq(user_id))
                .filter(images::Column::Id.lt(anchor.id))
                .order_by_desc(images::Column::Id);

            if params.favorite.is_some() && params.deleted.is_none() {
                query = query
                    .filter(images::Column::IsFavorite.eq(true))
                    .filter(images::Column::DeletedAt.is_null())
                    .order_by_desc(images::Column::Id)
            } else if params.deleted.is_some() && params.favorite.is_none() {
                query = query
                    .filter(images::Column::DeletedAt.is_not_null())
                    .order_by_desc(images::Column::DeletedAt)
            } else {
                query = query
                    .filter(images::Column::DeletedAt.is_null())
                    .order_by_desc(images::Column::Id)
            }
            let next_images = query.limit(num).all(db).await?;
            Ok(next_images)
        } else {
            Err(ModelError::EntityNotFound)
        }
    }
    pub async fn find_by_pid(db: &DatabaseConnection, pid: &Uuid) -> ModelResult<Self> {
        let user = Entity::find()
            .filter(
                model::query::condition()
                    .eq(images::Column::Pid, pid.clone())
                    .build(),
            )
            .one(db)
            .await?;
        user.ok_or_else(|| ModelError::EntityNotFound)
    }
    pub async fn find_x_images_by_user_id(
        db: &DatabaseConnection,
        id: i32,
        is_favorite: bool,
        is_deleted: bool,
        num: u64,
    ) -> ModelResult<Vec<Self>> {
        let mut condition = Condition::all().add(images::Column::UserId.eq(id));

        if is_deleted {
            condition = condition.add(images::Column::DeletedAt.is_not_null());
        } else {
            condition = condition.add(images::Column::DeletedAt.is_null());
            if is_favorite {
                condition = condition.add(images::Column::IsFavorite.eq(true));
            }
        }

        let order_column = if is_deleted {
            images::Column::DeletedAt
        } else {
            images::Column::UpdatedAt
        };

        let results = Entity::find()
            .filter(condition)
            .limit(num)
            .order_by_desc(order_column)
            .all(db)
            .await?;

        Ok(results)
    }

    pub async fn find_all_by_user_id(
        db: &DatabaseConnection,
        id: i32,
        fav: bool,
    ) -> ModelResult<Vec<Self>> {
        let mut condition = Condition::all()
            .add(images::Column::UserId.eq(id))
            .add(images::Column::DeletedAt.is_null());
        if fav {
            condition = condition.add(images::Column::IsFavorite.eq(true));
        }
        let results = Entity::find()
            .filter(condition)
            .order_by_desc(images::Column::UpdatedAt)
            .all(db)
            .await?;
        Ok(results)
    }
    pub async fn find_all_del_by_user_id(
        db: &DatabaseConnection,
        id: i32,
    ) -> ModelResult<Vec<Self>> {
        let condition = Condition::all()
            .add(images::Column::UserId.eq(id))
            .add(images::Column::DeletedAt.is_not_null());
        let list = Entity::find()
            .filter(condition)
            .order_by_desc(images::Column::DeletedAt)
            .all(db)
            .await?;
        Ok(list)
    }
    pub async fn find_by_request_id(
        db: &DatabaseConnection,
        request_id: &str,
    ) -> ModelResult<Self> {
        let condition = Condition::all().add(images::Column::FalAiRequestId.eq(request_id));
        let image = Entity::find()
            .filter(condition)
            .one(db)
            .await?
            .ok_or_else(|| ModelError::EntityNotFound);
        image
    }
    pub async fn favorite_image_toggle(self, db: &impl ConnectionTrait) -> ModelResult<Model> {
        let time = chrono::Utc::now().into();
        let new_bool = !self.is_favorite;
        let mut new = ActiveModel::from(self);
        new.is_favorite = ActiveValue::set(new_bool);
        new.updated_at = ActiveValue::set(time);
        let image = new.update(db).await?;
        Ok(image)
    }
    pub async fn delete_image(self, db: &impl ConnectionTrait) -> ModelResult<Model> {
        let time = chrono::Utc::now().into();
        let mut new = ActiveModel::from(self);
        new.deleted_at = ActiveValue::set(Some(time));
        new.updated_at = ActiveValue::set(time);
        let image = new.update(db).await?;
        Ok(image)
    }
    pub async fn restore_image(self, db: &impl ConnectionTrait) -> ModelResult<Model> {
        let mut new = ActiveModel::from(self);
        new.updated_at = ActiveValue::set(chrono::Utc::now().into());
        new.deleted_at = ActiveValue::set(None);
        let image = new.update(db).await?;
        Ok(image)
    }
}

impl Entity {
    /// Records the outcome of fal's webhook: the image URL (status Processing,
    /// until the copy to S3 completes it) or `None` for a failure. Only an
    /// image no webhook has settled yet changes, in one conditional update, so
    /// `None` back means another delivery of the same webhook got there first.
    pub async fn settle_from_webhook(
        db: &impl ConnectionTrait,
        id: i32,
        image_url: Option<String>,
    ) -> ModelResult<Option<Model>> {
        let status = if image_url.is_some() {
            Status::Processing
        } else {
            Status::Failed
        };
        let settle = ActiveModel {
            id: ActiveValue::Unchanged(id),
            status: ActiveValue::Set(status),
            image_url_fal: ActiveValue::Set(image_url),
            updated_at: ActiveValue::Set(chrono::Utc::now().into()),
            ..Default::default()
        };
        match Entity::update(settle)
            .filter(images::Column::Status.ne(Status::Completed))
            .filter(images::Column::Status.ne(Status::Failed))
            .filter(images::Column::ImageUrlFal.is_null())
            .exec(db)
            .await
        {
            Ok(image) => Ok(Some(image)),
            Err(DbErr::RecordNotUpdated) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Marks an image Completed once it is copied to S3. Only an image still
    /// Processing changes: `None` back means it was completed or given up on
    /// (and refunded) already.
    pub async fn complete_copy(db: &impl ConnectionTrait, id: i32) -> ModelResult<Option<Model>> {
        Self::change_status(db, id, Status::Processing, Status::Completed).await
    }

    /// Marks an image Failed when its copy to S3 is given up on. Only an image
    /// still Processing changes: `None` back means it was completed or given
    /// up on already, so it must not be refunded again.
    pub async fn fail_copy(db: &impl ConnectionTrait, id: i32) -> ModelResult<Option<Model>> {
        Self::change_status(db, id, Status::Processing, Status::Failed).await
    }

    async fn change_status(
        db: &impl ConnectionTrait,
        id: i32,
        from: Status,
        to: Status,
    ) -> ModelResult<Option<Model>> {
        let change = ActiveModel {
            id: ActiveValue::Unchanged(id),
            status: ActiveValue::Set(to),
            updated_at: ActiveValue::Set(chrono::Utc::now().into()),
            ..Default::default()
        };
        match Entity::update(change)
            .filter(images::Column::Status.eq(from))
            .exec(db)
            .await
        {
            Ok(image) => Ok(Some(image)),
            Err(DbErr::RecordNotUpdated) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::test_db;
    use futures::future::join_all;

    #[tokio::test]
    #[ignore = "needs a throwaway database, see models::test_db"]
    #[serial_test::serial(database)]
    async fn only_one_of_many_simultaneous_webhooks_settles_an_image() {
        let db = test_db::connect().await;
        let image = Entity::find()
            .one(&db)
            .await
            .unwrap()
            .expect("an Images row");
        // An image fal has not reported on yet.
        let mut pending: ActiveModel = image.clone().into();
        pending.status = ActiveValue::Set(Status::Pending);
        pending.image_url_fal = ActiveValue::Set(None);
        pending.update(&db).await.unwrap();

        let failures =
            join_all((0..10).map(|_| Entity::settle_from_webhook(&db, image.id, None))).await;
        let late_success =
            Entity::settle_from_webhook(&db, image.id, Some("https://fal/x.png".into()))
                .await
                .unwrap();
        let after = Entity::find_by_id(image.id)
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        image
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
            "a settled image does not change again"
        );
        assert_eq!((after.status, after.image_url_fal), (Status::Failed, None));
    }
}
