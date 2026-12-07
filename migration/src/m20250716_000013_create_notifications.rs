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
            "notification",
            &["Message", "System_update", "Promotion"],
        )
        .await?;

        manager
            .create_table(
                table_auto_tz(Notification::Table)
                    .col(pk_auto(Notification::Id))
                    .col(uuid(Notification::Pid).unique_key())
                    .col(integer(Notification::UserId))
                    .col(string_len(Notification::Message, 255))
                    .col(boolean(Notification::Read).default(false))
                    .col(text_null(Notification::Link))
                    .col(custom(Notification::Type, Alias::new("notification")).default("Message"))
                    .foreign_key(
                        ForeignKey::create()
                            .name("Notification_user_id_fkey")
                            .from(Notification::Table, Notification::UserId)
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
                    .name("Notification_user_id_idx")
                    .table(Notification::Table)
                    .col(Notification::UserId)
                    .to_owned(),
            )
            .await?;

        // The unread count of a user.
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("Notification_user_id_read_idx")
                    .table(Notification::Table)
                    .col(Notification::UserId)
                    .col(Notification::Read)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Notification::Table).to_owned())
            .await?;
        drop_enums(manager, &["notification"]).await
    }
}

#[derive(DeriveIden)]
enum Notification {
    #[sea_orm(iden = "Notification")]
    Table,
    Id,
    Pid,
    UserId,
    Message,
    Read,
    Link,
    Type,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
}
