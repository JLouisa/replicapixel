use loco_rs::schema::table_auto_tz;
use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                table_auto_tz(Packs::Table)
                    .col(pk_auto(Packs::Id))
                    .col(uuid(Packs::Pid).unique_key())
                    .col(text(Packs::PackPrompts))
                    .col(integer(Packs::Credits))
                    .col(string_len(Packs::Title, 255))
                    .col(text(Packs::FullDescription))
                    .col(string_len(Packs::ShortDescription, 255))
                    .col(integer(Packs::NumImages))
                    .col(integer(Packs::NumInferenceSteps).default(50))
                    .col(
                        array_null(Packs::Features, ColumnType::Text)
                            .default(Expr::cust("ARRAY[]::text[]")),
                    )
                    // Image keys (see src/domain/web_images.rs), cover first.
                    .col(
                        array_null(Packs::Images, ColumnType::Text)
                            .default(Expr::cust("ARRAY[]::text[]")),
                    )
                    .col(text(Packs::MainImage).default("url"))
                    .col(integer(Packs::Used).default(0))
                    .col(integer(Packs::Stars).default(5))
                    .col(boolean(Packs::Popular).default(false))
                    .col(string_len(Packs::TitleUrl, 255).unique_key())
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx-packs-pid")
                    .table(Packs::Table)
                    .col(Packs::Pid)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx-title-pid")
                    .table(Packs::Table)
                    .col(Packs::TitleUrl)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Packs::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Packs {
    #[sea_orm(iden = "Packs")]
    Table,
    Id,
    Pid,
    PackPrompts,
    Credits,
    Title,
    FullDescription,
    ShortDescription,
    NumImages,
    NumInferenceSteps,
    Features,
    Images,
    MainImage,
    Used,
    Stars,
    Popular,
    TitleUrl,
}
