use loco_rs::schema::table_auto_tz;
use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                table_auto_tz(Transactions::Table)
                    .col(pk_auto(Transactions::Id))
                    .col(uuid(Transactions::Pid).unique_key())
                    .col(integer(Transactions::UserId))
                    .col(integer(Transactions::PlanId))
                    .col(integer(Transactions::CreditAmount))
                    .col(integer(Transactions::ModelAmount))
                    .col(string_len(Transactions::Currency, 16))
                    // Stripe Checkout session id.
                    .col(string_len(Transactions::PaymentId, 255))
                    .col(custom(Transactions::Status, Alias::new("status")))
                    .col(big_integer(Transactions::PaymentAmount))
                    .foreign_key(
                        ForeignKey::create()
                            .name("Transactions_user_id_fkey")
                            .from(Transactions::Table, Transactions::UserId)
                            .to(Users::Table, Users::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    // A plan with purchases cannot be deleted.
                    .foreign_key(
                        ForeignKey::create()
                            .name("Transactions_plan_id_fkey")
                            .from(Transactions::Table, Transactions::PlanId)
                            .to(Plans::Table, Plans::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;

        for (name, column) in [
            ("idx-transactions-pid", Transactions::Pid),
            ("idx-transactions-user_id", Transactions::UserId),
        ] {
            manager
                .create_index(
                    Index::create()
                        .if_not_exists()
                        .name(name)
                        .table(Transactions::Table)
                        .col(column)
                        .to_owned(),
                )
                .await?;
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Transactions::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Transactions {
    #[sea_orm(iden = "Transactions")]
    Table,
    Id,
    Pid,
    UserId,
    PlanId,
    CreditAmount,
    ModelAmount,
    Currency,
    PaymentId,
    Status,
    PaymentAmount,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Plans {
    #[sea_orm(iden = "Plans")]
    Table,
    Id,
}
