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
            "aspect_ratio",
            &["Widescreen", "Portrait", "Square"],
        )
        .await?;

        manager
            .create_table(
                table_auto_tz(Videos::Table)
                    .col(pk_auto(Videos::Id))
                    .col(uuid(Videos::Pid).unique_key())
                    .col(integer(Videos::UserId))
                    .col(text(Videos::Title))
                    .col(text(Videos::UserPrompt))
                    .col(text(Videos::SysPrompt))
                    .col(text_null(Videos::NegativePrompt))
                    .col(text(Videos::Alt))
                    .col(integer(Videos::Duration).default(8))
                    .col(boolean(Videos::EnhancePrompt).default(false))
                    .col(boolean(Videos::GenerateAudio).default(true))
                    .col(integer_null(Videos::Seed))
                    .col(custom(Videos::Status, Alias::new("status")))
                    .col(custom(Videos::AspectRatio, Alias::new("aspect_ratio")))
                    .col(integer(Videos::VideoCost).default(80))
                    .col(string_len_null(Videos::FalAiRequestId, 255))
                    .col(boolean(Videos::IsFavorite).default(false))
                    .col(timestamp_with_time_zone_null(Videos::DeletedAt))
                    .col(string_len(Videos::VideoS3Key, 255))
                    .col(text_null(Videos::VideoUrlFal))
                    .col(string_len(Videos::ThumbnailS3Key, 255))
                    .foreign_key(
                        ForeignKey::create()
                            .name("Videos_user_id_fkey")
                            .from(Videos::Table, Videos::UserId)
                            .to(Users::Table, Users::Id)
                            .on_update(ForeignKeyAction::Cascade)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        // One video per fal.ai request: the webhook settles it by request id.
        // A separate index, so databases made before it get it too.
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("Videos_fal_ai_request_id_key")
                    .table(Videos::Table)
                    .col(Videos::FalAiRequestId)
                    .unique()
                    .to_owned(),
            )
            .await?;

        for (name, column) in [
            ("idx-fal_ai_request_id-video", Videos::FalAiRequestId),
            ("idx-video-pid", Videos::Pid),
            ("idx-video-user_id", Videos::UserId),
        ] {
            manager
                .create_index(
                    Index::create()
                        .if_not_exists()
                        .name(name)
                        .table(Videos::Table)
                        .col(column)
                        .to_owned(),
                )
                .await?;
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Videos::Table).to_owned())
            .await?;
        drop_enums(manager, &["aspect_ratio"]).await
    }
}

#[derive(DeriveIden)]
enum Videos {
    #[sea_orm(iden = "Videos")]
    Table,
    Id,
    Pid,
    UserId,
    Title,
    UserPrompt,
    SysPrompt,
    NegativePrompt,
    Alt,
    Duration,
    EnhancePrompt,
    GenerateAudio,
    Seed,
    Status,
    AspectRatio,
    VideoCost,
    FalAiRequestId,
    IsFavorite,
    DeletedAt,
    #[sea_orm(iden = "video_s3_key")]
    VideoS3Key,
    VideoUrlFal,
    #[sea_orm(iden = "thumbnail_s3_key")]
    ThumbnailS3Key,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
}
