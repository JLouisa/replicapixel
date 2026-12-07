use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Stripe Checkout sessions already credited, so a redelivered webhook is a
/// no-op.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(HandledStripeEvents::Table)
                    .if_not_exists()
                    .col(text(HandledStripeEvents::SessionId).primary_key())
                    .col(
                        custom(HandledStripeEvents::ProcessedAt, Alias::new("timestamp(3)"))
                            .default(Expr::current_timestamp()),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(HandledStripeEvents::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum HandledStripeEvents {
    Table,
    SessionId,
    ProcessedAt,
}
