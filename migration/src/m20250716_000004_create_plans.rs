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
            "plan_names",
            &[
                "Basic",
                "Premium",
                "Max",
                "BasicPlus",
                "PremiumPlus",
                "MaxPlus",
            ],
        )
        .await?;
        create_enum(manager, "plan_category", &["Main", "Sub"]).await?;

        manager
            .create_table(
                table_auto_tz(Plans::Table)
                    .col(pk_auto(Plans::Id))
                    .col(uuid(Plans::Pid).unique_key())
                    .col(text(Plans::Name).unique_key())
                    .col(custom(Plans::PlanName, Alias::new("plan_names")).unique_key())
                    .col(integer(Plans::CreditAmount))
                    .col(integer(Plans::ModelAmount))
                    .col(big_integer(Plans::PriceCents))
                    .col(text(Plans::StripePriceId).unique_key())
                    .col(string_len(Plans::Subtitle, 255))
                    .col(
                        array_null(Plans::Features, ColumnType::Text)
                            .default(Expr::cust("ARRAY[]::text[]")),
                    )
                    .col(string_len(Plans::Cta, 255))
                    .col(boolean(Plans::IsPopular).default(false))
                    .col(custom(Plans::Category, Alias::new("plan_category")).default("Sub"))
                    // Credits of the "plus" version of a plan.
                    .col(integer_null(Plans::CreditAmountPlus))
                    .col(integer_null(Plans::ModelAmountPlus))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx-plan-pid")
                    .table(Plans::Table)
                    .col(Plans::Pid)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Plans::Table).to_owned())
            .await?;
        drop_enums(manager, &["plan_names", "plan_category"]).await
    }
}

#[derive(DeriveIden)]
enum Plans {
    #[sea_orm(iden = "Plans")]
    Table,
    Id,
    Pid,
    Name,
    PlanName,
    CreditAmount,
    ModelAmount,
    PriceCents,
    StripePriceId,
    Subtitle,
    Features,
    Cta,
    IsPopular,
    Category,
    CreditAmountPlus,
    ModelAmountPlus,
}
