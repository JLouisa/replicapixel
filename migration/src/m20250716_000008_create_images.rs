use loco_rs::schema::table_auto_tz;
use sea_orm_migration::{prelude::*, schema::*};

use crate::enums::{create_enum, drop_enums};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        create_enum(manager, "image_format", &["png", "jpg", "zip"]).await?;
        create_enum(
            manager,
            "image_size",
            &[
                "Square",
                "SquareHD",
                "Portrait43",
                "Portrait169",
                "Landscape43",
                "Landscape169",
            ],
        )
        .await?;

        manager
            .create_table(
                table_auto_tz(Images::Table)
                    .col(pk_auto(Images::Id))
                    .col(uuid(Images::Pid).unique_key())
                    .col(integer(Images::UserId))
                    .col(integer_null(Images::TrainingModelId))
                    .col(integer_null(Images::PackId))
                    .col(text(Images::UserPrompt))
                    .col(text(Images::SysPrompt))
                    .col(text(Images::Alt))
                    .col(integer(Images::NumInferenceSteps))
                    .col(custom(Images::ContentType, Alias::new("image_format")))
                    .col(custom(Images::Status, Alias::new("status")))
                    .col(custom(Images::ImageSize, Alias::new("image_size")))
                    .col(string_len_null(Images::FalAiRequestId, 255))
                    .col(integer_null(Images::Width))
                    .col(integer_null(Images::Height))
                    .col(string_len(Images::ImageS3Key, 255))
                    .col(text_null(Images::ImageUrlFal))
                    .col(boolean(Images::IsFavorite).default(false))
                    .col(timestamp_with_time_zone_null(Images::DeletedAt))
                    .col(integer(Images::ImageCost).default(2))
                    .foreign_key(
                        ForeignKey::create()
                            .name("Images_user_id_fkey")
                            .from(Images::Table, Images::UserId)
                            .to(Users::Table, Users::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("Images_training_model_id_fkey")
                            .from(Images::Table, Images::TrainingModelId)
                            .to(TrainingModels::Table, TrainingModels::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("Images_pack_id_fkey")
                            .from(Images::Table, Images::PackId)
                            .to(Packs::Table, Packs::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        // One image per fal.ai request: the webhook settles it by request id.
        // A separate index, so databases made before it get it too.
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("Images_fal_ai_request_id_key")
                    .table(Images::Table)
                    .col(Images::FalAiRequestId)
                    .unique()
                    .to_owned(),
            )
            .await?;

        for (name, column) in [
            ("idx-fal_ai_request_id-image", Images::FalAiRequestId),
            ("idx-images-created_at", Images::CreatedAt),
            ("idx-images-pid", Images::Pid),
            ("idx-images-training_model_id", Images::TrainingModelId),
            ("idx-images-updated_at", Images::UpdatedAt),
            ("idx-images-user_id", Images::UserId),
        ] {
            manager
                .create_index(
                    Index::create()
                        .if_not_exists()
                        .name(name)
                        .table(Images::Table)
                        .col(column)
                        .to_owned(),
                )
                .await?;
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Images::Table).to_owned())
            .await?;
        drop_enums(manager, &["image_format", "image_size"]).await
    }
}

#[derive(DeriveIden)]
enum Images {
    #[sea_orm(iden = "Images")]
    Table,
    Id,
    Pid,
    UserId,
    TrainingModelId,
    PackId,
    UserPrompt,
    SysPrompt,
    Alt,
    NumInferenceSteps,
    ContentType,
    Status,
    ImageSize,
    FalAiRequestId,
    Width,
    Height,
    #[sea_orm(iden = "image_s3_key")]
    ImageS3Key,
    ImageUrlFal,
    IsFavorite,
    DeletedAt,
    CreatedAt,
    UpdatedAt,
    ImageCost,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
}

#[derive(DeriveIden)]
enum TrainingModels {
    #[sea_orm(iden = "TrainingModels")]
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Packs {
    #[sea_orm(iden = "Packs")]
    Table,
    Id,
}
