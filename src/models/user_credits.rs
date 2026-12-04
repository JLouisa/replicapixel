pub use super::_entities::user_credits::{ActiveModel, Entity, Model};
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::Expr;
pub type UserCredits = Entity;
use super::{_entities::user_credits, UserModel};
use loco_rs::prelude::*;
use serde::Serialize;

pub trait CostCreditsTrait {
    fn cost(&self) -> i32;
}

pub trait AddCreditsTrait {
    fn credits(&self) -> i32;
    fn model(&self) -> i32;
}

pub struct UserCreditsInit {
    pub pid: Uuid,
    pub model_amount: i32,
    pub credit_amount: i32,
}
impl Default for UserCreditsInit {
    fn default() -> Self {
        Self {
            pid: Uuid::new_v4(),
            model_amount: 0,
            credit_amount: 0,
        }
    }
}
impl UserCreditsInit {
    pub fn update(&self, item: &mut ActiveModel) {
        item.credit_amount = Set(self.credit_amount.clone());
        item.model_amount = Set(self.model_amount.clone());
    }
}

pub struct UserCreditsNew {
    pub pid: Uuid,
    pub user_id: i32,
    pub model_amount: i32,
    pub credit_amount: i32,
}
impl UserCreditsNew {
    pub fn new(user_id: i32) -> Self {
        let init = UserCreditsInit::default();
        Self {
            pid: init.pid,
            user_id,
            model_amount: init.model_amount,
            credit_amount: init.credit_amount,
        }
    }
    pub fn update(&self, item: &mut ActiveModel) {
        item.model_amount = Set(self.model_amount.clone());
        item.credit_amount = Set(self.credit_amount.clone());
    }
    pub async fn add(&self, user_id: i32, ctx: &AppContext) -> Result<UserCreditsClient> {
        let init = UserCreditsNew::new(user_id);
        let mut item = ActiveModel {
            ..Default::default()
        };

        item.pid = Set(init.pid);
        item.user_id = Set(user_id);
        item.model_amount = Set(init.model_amount);
        item.credit_amount = Set(init.credit_amount);

        let item = item.insert(&ctx.db).await?;
        Ok(item.into())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct UserCreditsClient {
    pub id: i32,
    pub pid: Uuid,
    pub user_id: i32,
    pub model_amount: i32,
    pub credit_amount: i32,
}
impl UserCreditsClient {
    pub fn update(&self, item: &mut ActiveModel) {
        item.id = Set(self.id);
        item.pid = Set(self.pid.clone());
        item.user_id = Set(self.user_id.clone());
        item.credit_amount = Set(self.credit_amount.clone());
        item.model_amount = Set(self.model_amount.clone());
    }
    pub async fn load_item(&self, ctx: &AppContext) -> Result<Self> {
        let item = Entity::find_by_id(self.id).one(&ctx.db).await?;
        item.ok_or_else(|| Error::NotFound).map(|item| item.into())
    }
    pub async fn load_item_by_user_id(ctx: &AppContext, user: &UserModel) -> Result<Model> {
        let item = Model::find_by_user_id(&ctx.db, user.id).await?;
        Ok(item)
    }
    pub async fn save(&self, ctx: &AppContext) -> Result<Self> {
        let mut item = ActiveModel {
            ..Default::default()
        };
        self.update(&mut item);
        let item = item.update(&ctx.db).await?;
        Ok(item.into())
    }
}
impl From<Model> for UserCreditsClient {
    fn from(item: Model) -> Self {
        Self {
            id: item.id,
            pid: item.pid,
            user_id: item.user_id,
            credit_amount: item.credit_amount,
            model_amount: item.model_amount,
        }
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

impl Model {
    pub fn update(&self, item: &mut ActiveModel) {
        item.id = Set(self.id);
        item.pid = Set(self.pid.clone());
        item.user_id = Set(self.user_id.clone());
        item.credit_amount = Set(self.credit_amount.clone());
        item.model_amount = Set(self.model_amount.clone());
    }
    pub async fn load_item(&self, db: &impl ConnectionTrait) -> Result<Self> {
        let item = Entity::find_by_id(self.id).one(db).await?;
        item.ok_or_else(|| Error::NotFound).map(|item| item.into())
    }
    pub async fn load_item_by_user_id(db: &impl ConnectionTrait, user: &UserModel) -> Result<Self> {
        let item = Model::find_by_user_id(db, user.id).await?;
        Ok(item)
    }
}

// implement your write-oriented logic here
impl ActiveModel {
    pub async fn save(credit: &Model, db: &impl ConnectionTrait) -> ModelResult<Self> {
        let item = ActiveModel {
            id: ActiveValue::set(credit.id.clone()),
            pid: ActiveValue::set(credit.pid.clone()),
            user_id: ActiveValue::set(credit.user_id.clone()),
            credit_amount: ActiveValue::set(credit.credit_amount.clone()),
            model_amount: ActiveValue::set(credit.model_amount.clone()),
            ..Default::default()
        };

        let item = item.insert(db).await?;

        Ok(item.into())
    }
}

// implement your read-oriented logic here
impl Model {
    pub async fn find_by_user_id(db: &impl ConnectionTrait, user_id: i32) -> ModelResult<Model> {
        let user_credits = user_credits::Entity::find()
            .filter(
                model::query::condition()
                    .eq(user_credits::Column::UserId, user_id)
                    .build(),
            )
            .one(db)
            .await?;
        user_credits.ok_or_else(|| ModelError::EntityNotFound)
    }
}

/// Credits and model trainings only ever change through one conditional SQL
/// update (`credit_amount = credit_amount - n`), never "read the row, compute,
/// write it back": with two requests at once (two generations, or a generation
/// and a Stripe payment) the second write would undo the first.
impl Entity {
    /// Takes `credits` from the user if they have that many. `None` when they
    /// do not, and then nothing changes.
    pub async fn spend_credits(
        db: &impl ConnectionTrait,
        user_id: i32,
        credits: i32,
    ) -> ModelResult<Option<Model>> {
        Self::spend(db, user_id, user_credits::Column::CreditAmount, credits).await
    }

    /// Takes one model training from the user if they have one left. `None`
    /// when they do not, and then nothing changes.
    pub async fn spend_model_training(
        db: &impl ConnectionTrait,
        user_id: i32,
    ) -> ModelResult<Option<Model>> {
        Self::spend(db, user_id, user_credits::Column::ModelAmount, 1).await
    }

    /// Adds credits and model trainings: a purchase, or a refund after a failure.
    pub async fn add_credits(
        db: &impl ConnectionTrait,
        user_id: i32,
        credits: i32,
        model_trainings: i32,
    ) -> ModelResult<Model> {
        use user_credits::Column;
        if credits < 0 || model_trainings < 0 {
            return Err(ModelError::msg("credits to add cannot be negative"));
        }
        Entity::update_many()
            .col_expr(
                Column::CreditAmount,
                Expr::col(Column::CreditAmount).add(credits),
            )
            .col_expr(
                Column::ModelAmount,
                Expr::col(Column::ModelAmount).add(model_trainings),
            )
            .col_expr(Column::UpdatedAt, Expr::current_timestamp().into())
            .filter(Column::UserId.eq(user_id))
            .exec_with_returning(db)
            .await?
            .into_iter()
            .next()
            .ok_or(ModelError::EntityNotFound)
    }

    async fn spend(
        db: &impl ConnectionTrait,
        user_id: i32,
        column: user_credits::Column,
        amount: i32,
    ) -> ModelResult<Option<Model>> {
        use user_credits::Column;
        if amount < 0 {
            return Err(ModelError::msg("amount to spend cannot be negative"));
        }
        Ok(Entity::update_many()
            .col_expr(column, Expr::col(column).sub(amount))
            .col_expr(Column::UpdatedAt, Expr::current_timestamp().into())
            .filter(Column::UserId.eq(user_id))
            .filter(column.gte(amount))
            .exec_with_returning(db)
            .await?
            .into_iter()
            .next())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::test_db;
    use futures::future::join_all;

    async fn set_balance(db: &DatabaseConnection, user_id: i32, credits: i32, trainings: i32) {
        use user_credits::Column;
        Entity::update_many()
            .col_expr(Column::CreditAmount, Expr::value(credits))
            .col_expr(Column::ModelAmount, Expr::value(trainings))
            .filter(Column::UserId.eq(user_id))
            .exec(db)
            .await
            .unwrap();
    }

    fn succeeded(results: &[ModelResult<Option<Model>>]) -> usize {
        results.iter().filter(|r| matches!(r, Ok(Some(_)))).count()
    }

    #[tokio::test]
    #[ignore = "needs a throwaway database, see models::test_db"]
    #[serial_test::serial(database)]
    async fn simultaneous_spends_and_purchases_all_count() {
        let db = test_db::connect().await;
        let row = Entity::find()
            .one(&db)
            .await
            .unwrap()
            .expect("a UserCredits row");
        set_balance(&db, row.user_id, 10, 0).await;

        let spends = join_all((0..30).map(|_| Entity::spend_credits(&db, row.user_id, 1)));
        let purchases = join_all((0..20).map(|_| Entity::add_credits(&db, row.user_id, 1, 0)));
        let (spends, purchases) = tokio::join!(spends, purchases);
        let after = Model::find_by_user_id(&db, row.user_id).await.unwrap();
        row.clone()
            .into_active_model()
            .reset_all()
            .update(&db)
            .await
            .unwrap();

        assert!(purchases.iter().all(Result::is_ok));
        let spent = succeeded(&spends) as i32;
        assert_eq!(
            after.credit_amount,
            10 + 20 - spent,
            "no spend or purchase lost"
        );
        assert!(after.credit_amount >= 0);
    }

    #[tokio::test]
    #[ignore = "needs a throwaway database, see models::test_db"]
    #[serial_test::serial(database)]
    async fn simultaneous_spends_never_exceed_the_balance() {
        let db = test_db::connect().await;
        let row = Entity::find()
            .one(&db)
            .await
            .unwrap()
            .expect("a UserCredits row");
        set_balance(&db, row.user_id, 5, 1).await;

        let spends = join_all((0..20).map(|_| Entity::spend_credits(&db, row.user_id, 1))).await;
        let trainings =
            join_all((0..5).map(|_| Entity::spend_model_training(&db, row.user_id))).await;
        let one_more = Entity::spend_credits(&db, row.user_id, 1).await.unwrap();
        let after = Model::find_by_user_id(&db, row.user_id).await.unwrap();
        row.clone()
            .into_active_model()
            .reset_all()
            .update(&db)
            .await
            .unwrap();

        assert_eq!(succeeded(&spends), 5, "only 5 credits to spend");
        assert_eq!(succeeded(&trainings), 1, "only 1 training to spend");
        assert!(one_more.is_none());
        assert_eq!((after.credit_amount, after.model_amount), (0, 0));
    }
}
