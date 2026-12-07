use loco_rs::schema::table_auto_tz;
use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                table_auto_tz(PacksTranslations::Table)
                    .col(pk_auto(PacksTranslations::Id))
                    .col(integer(PacksTranslations::PackId))
                    .col(custom(PacksTranslations::Language, Alias::new("language")))
                    .col(string_len(PacksTranslations::Title, 255))
                    .col(string_len(PacksTranslations::ShortDescription, 255))
                    .col(text(PacksTranslations::FullDescription))
                    .col(
                        array_null(PacksTranslations::Features, ColumnType::Text)
                            .default(Expr::cust("ARRAY[]::text[]")),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("Packs_translations_pack_id_fkey")
                            .from(PacksTranslations::Table, PacksTranslations::PackId)
                            .to(Packs::Table, Packs::Id)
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
                    .name("Packs_translations_pack_id_idx")
                    .table(PacksTranslations::Table)
                    .col(PacksTranslations::PackId)
                    .to_owned(),
            )
            .await?;

        // One translation per pack and language.
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("Packs_translations_pack_id_language_key")
                    .table(PacksTranslations::Table)
                    .col(PacksTranslations::PackId)
                    .col(PacksTranslations::Language)
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(PacksTranslations::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum PacksTranslations {
    #[sea_orm(iden = "Packs_translations")]
    Table,
    Id,
    PackId,
    Language,
    Title,
    ShortDescription,
    FullDescription,
    Features,
}

#[derive(DeriveIden)]
enum Packs {
    #[sea_orm(iden = "Packs")]
    Table,
    Id,
}
