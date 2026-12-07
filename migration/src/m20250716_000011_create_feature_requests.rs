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
            "feature_status",
            &[
                "Suggested",
                "Planned",
                "In_progress",
                "Completed",
                "Rejected",
            ],
        )
        .await?;

        manager
            .create_table(
                table_auto_tz(FeatureRequest::Table)
                    .col(pk_auto(FeatureRequest::Id))
                    .col(integer(FeatureRequest::UserId))
                    .col(string_len(FeatureRequest::Title, 255))
                    .col(text(FeatureRequest::Description))
                    .col(
                        custom(FeatureRequest::Status, Alias::new("feature_status"))
                            .default("Suggested"),
                    )
                    .col(integer(FeatureRequest::Votes).default(0))
                    .foreign_key(
                        ForeignKey::create()
                            .name("FeatureRequest_user_id_fkey")
                            .from(FeatureRequest::Table, FeatureRequest::UserId)
                            .to(Users::Table, Users::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;

        for (name, column) in [
            ("FeatureRequest_created_at_idx", FeatureRequest::CreatedAt),
            ("FeatureRequest_status_idx", FeatureRequest::Status),
            ("FeatureRequest_user_id_idx", FeatureRequest::UserId),
        ] {
            manager
                .create_index(
                    Index::create()
                        .if_not_exists()
                        .name(name)
                        .table(FeatureRequest::Table)
                        .col(column)
                        .to_owned(),
                )
                .await?;
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(FeatureRequest::Table).to_owned())
            .await?;
        drop_enums(manager, &["feature_status"]).await
    }
}

#[derive(DeriveIden)]
enum FeatureRequest {
    #[sea_orm(iden = "FeatureRequest")]
    Table,
    Id,
    UserId,
    Title,
    Description,
    Status,
    Votes,
    CreatedAt,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
}
