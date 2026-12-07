use loco_rs::schema::table_auto_tz;
use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                table_auto_tz(FeatureVote::Table)
                    .col(pk_auto(FeatureVote::Id))
                    .col(integer(FeatureVote::UserId))
                    .col(integer(FeatureVote::FeatureRequestId))
                    .foreign_key(
                        ForeignKey::create()
                            .name("FeatureVote_user_id_fkey")
                            .from(FeatureVote::Table, FeatureVote::UserId)
                            .to(Users::Table, Users::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("FeatureVote_feature_request_id_fkey")
                            .from(FeatureVote::Table, FeatureVote::FeatureRequestId)
                            .to(FeatureRequest::Table, FeatureRequest::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;

        for (name, column) in [
            (
                "FeatureVote_feature_request_id_idx",
                FeatureVote::FeatureRequestId,
            ),
            ("FeatureVote_user_id_idx", FeatureVote::UserId),
        ] {
            manager
                .create_index(
                    Index::create()
                        .if_not_exists()
                        .name(name)
                        .table(FeatureVote::Table)
                        .col(column)
                        .to_owned(),
                )
                .await?;
        }

        // One vote per user and feature request.
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("FeatureVote_user_id_feature_request_id_key")
                    .table(FeatureVote::Table)
                    .col(FeatureVote::UserId)
                    .col(FeatureVote::FeatureRequestId)
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(FeatureVote::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum FeatureVote {
    #[sea_orm(iden = "FeatureVote")]
    Table,
    Id,
    UserId,
    FeatureRequestId,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
}

#[derive(DeriveIden)]
enum FeatureRequest {
    #[sea_orm(iden = "FeatureRequest")]
    Table,
    Id,
}
