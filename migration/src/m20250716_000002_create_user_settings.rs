use loco_rs::schema::table_auto_tz;
use sea_orm_migration::{prelude::*, schema::*};

use crate::enums::{create_enum, drop_enums};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        create_enum(
            manager,
            "language",
            &["English", "Spanish", "German", "Italian", "Dutch"],
        )
        .await?;
        create_enum(manager, "theme_preference", &["Light", "Dark", "System"]).await?;

        manager
            .create_table(
                table_auto_tz(UserSettings::Table)
                    .col(pk_auto(UserSettings::Id))
                    .col(integer(UserSettings::UserId).unique_key())
                    .col(boolean(UserSettings::EnableNotificationEmail).default(true))
                    .col(boolean(UserSettings::EnableMarketingEmail).default(true))
                    .col(custom(UserSettings::Language, Alias::new("language")).default("English"))
                    .col(
                        custom(UserSettings::Theme, Alias::new("theme_preference"))
                            .default("System"),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("UserSettings_user_id_fkey")
                            .from(UserSettings::Table, UserSettings::UserId)
                            .to(Users::Table, Users::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("UserSettings_user_id_idx")
                    .table(UserSettings::Table)
                    .col(UserSettings::UserId)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(UserSettings::Table).to_owned())
            .await?;
        drop_enums(manager, &["language", "theme_preference"]).await
    }
}

#[derive(DeriveIden)]
enum UserSettings {
    #[sea_orm(iden = "UserSettings")]
    Table,
    Id,
    UserId,
    EnableNotificationEmail,
    EnableMarketingEmail,
    Language,
    Theme,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
}
