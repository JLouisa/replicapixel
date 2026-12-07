use loco_rs::schema::table_auto_tz;
use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                table_auto_tz(UserCredits::Table)
                    .col(pk_auto(UserCredits::Id))
                    .col(uuid(UserCredits::Pid).unique_key())
                    // One balance per user.
                    .col(integer(UserCredits::UserId).unique_key())
                    .col(integer(UserCredits::CreditAmount).default(0))
                    .col(integer(UserCredits::ModelAmount).default(0))
                    .foreign_key(
                        ForeignKey::create()
                            .name("UserCredits_user_id_fkey")
                            .from(UserCredits::Table, UserCredits::UserId)
                            .to(Users::Table, Users::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(UserCredits::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum UserCredits {
    #[sea_orm(iden = "UserCredits")]
    Table,
    Id,
    Pid,
    UserId,
    CreditAmount,
    ModelAmount,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
}
