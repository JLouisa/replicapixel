use loco_rs::schema::table_auto_tz;
use sea_orm_migration::{prelude::*, schema::*};

use crate::enums::{create_enum, drop_enums};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        create_enum(manager, "sex", &["Male", "Female"]).await?;
        create_enum(
            manager,
            "ethnicity",
            &[
                "White",
                "Black",
                "Pacific",
                "Hispanic",
                "Asian",
                "SouthEastAsian",
                "SouthAsian",
                "MiddleEastern",
            ],
        )
        .await?;
        create_enum(manager, "based_on", &["RealPerson", "CreateInfluencerAI"]).await?;
        create_enum(
            manager,
            "eye_color",
            &["Brown", "Blue", "Green", "Grey", "Hazel", "Red"],
        )
        .await?;
        // Listed in the replica form (CreateModel); no column uses it yet.
        create_enum(
            manager,
            "emotion",
            &[
                "Neutral", "Anger", "Disgust", "Fear", "Happy", "Sad", "Surprise",
            ],
        )
        .await?;
        // Training, image, video and transaction status.
        create_enum(
            manager,
            "status",
            &[
                "Pending",
                "Processing",
                "Training",
                "Completed",
                "Failed",
                "Cancelled",
            ],
        )
        .await?;

        manager
            .create_table(
                table_auto_tz(TrainingModels::Table)
                    .col(pk_auto(TrainingModels::Id))
                    .col(uuid(TrainingModels::Pid).unique_key())
                    .col(integer(TrainingModels::UserId))
                    .col(string_len(TrainingModels::Name, 255))
                    .col(integer(TrainingModels::Age))
                    .col(custom(TrainingModels::Sex, Alias::new("sex")))
                    .col(custom(TrainingModels::Ethnicity, Alias::new("ethnicity")))
                    .col(custom(TrainingModels::BasedOn, Alias::new("based_on")))
                    .col(custom(TrainingModels::EyeColor, Alias::new("eye_color")))
                    .col(boolean(TrainingModels::Bald).default(false))
                    .col(integer(TrainingModels::Steps))
                    .col(boolean(TrainingModels::CreateMask))
                    .col(boolean(TrainingModels::IsStyle))
                    .col(string_len(TrainingModels::TriggerWord, 255))
                    .col(text_null(TrainingModels::TensorPath))
                    .col(text_null(TrainingModels::Thumbnail))
                    .col(custom(TrainingModels::TrainingStatus, Alias::new("status")))
                    .col(json_binary_null(TrainingModels::FalOutput))
                    .col(json_binary_null(TrainingModels::TrainingImages))
                    .col(string_len_null(TrainingModels::FalAiRequestId, 255))
                    .col(string_len(TrainingModels::S3Key, 255))
                    .col(boolean(TrainingModels::IsVerified).default(false))
                    .col(timestamp_with_time_zone_null(TrainingModels::DeletedAt))
                    .foreign_key(
                        ForeignKey::create()
                            .name("TrainingModels_user_id_fkey")
                            .from(TrainingModels::Table, TrainingModels::UserId)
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
                    .name("idx-training_models-pid")
                    .table(TrainingModels::Table)
                    .col(TrainingModels::Pid)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx-user_id-id")
                    .table(TrainingModels::Table)
                    .col(TrainingModels::UserId)
                    .to_owned(),
            )
            .await?;

        // fal.ai webhooks find the training by its request id.
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx-fal_ai_request_id-training")
                    .table(TrainingModels::Table)
                    .col(TrainingModels::FalAiRequestId)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(TrainingModels::Table).to_owned())
            .await?;
        drop_enums(
            manager,
            &[
                "sex",
                "ethnicity",
                "based_on",
                "eye_color",
                "emotion",
                "status",
            ],
        )
        .await
    }
}

#[derive(DeriveIden)]
enum TrainingModels {
    #[sea_orm(iden = "TrainingModels")]
    Table,
    Id,
    Pid,
    UserId,
    Name,
    Age,
    Sex,
    Ethnicity,
    #[sea_orm(iden = "basedOn")]
    BasedOn,
    EyeColor,
    Bald,
    Steps,
    CreateMask,
    IsStyle,
    TriggerWord,
    TensorPath,
    Thumbnail,
    TrainingStatus,
    FalOutput,
    TrainingImages,
    FalAiRequestId,
    #[sea_orm(iden = "s3_key")]
    S3Key,
    IsVerified,
    DeletedAt,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
}
