use loco_rs::schema::table_auto_tz;
use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                table_auto_tz(PlansTranslations::Table)
                    .col(pk_auto(PlansTranslations::Id))
                    .col(integer(PlansTranslations::PlanId))
                    .col(custom(PlansTranslations::Language, Alias::new("language")))
                    .col(string_len(PlansTranslations::Name, 255))
                    .col(string_len(PlansTranslations::Subtitle, 255))
                    .col(
                        array_null(PlansTranslations::Features, ColumnType::Text)
                            .default(Expr::cust("ARRAY[]::text[]")),
                    )
                    .col(string_len(PlansTranslations::Cta, 255))
                    .foreign_key(
                        ForeignKey::create()
                            .name("Plans_translations_plan_id_fkey")
                            .from(PlansTranslations::Table, PlansTranslations::PlanId)
                            .to(Plans::Table, Plans::Id)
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
                    .name("Plans_translations_plan_id_idx")
                    .table(PlansTranslations::Table)
                    .col(PlansTranslations::PlanId)
                    .to_owned(),
            )
            .await?;

        // One translation per plan and language.
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("Plans_translations_plan_id_language_key")
                    .table(PlansTranslations::Table)
                    .col(PlansTranslations::PlanId)
                    .col(PlansTranslations::Language)
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(PlansTranslations::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum PlansTranslations {
    #[sea_orm(iden = "Plans_translations")]
    Table,
    Id,
    PlanId,
    Language,
    Name,
    Subtitle,
    Features,
    Cta,
}

#[derive(DeriveIden)]
enum Plans {
    #[sea_orm(iden = "Plans")]
    Table,
    Id,
}
