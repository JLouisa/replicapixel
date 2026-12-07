use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

/// fal.ai requests whose webhook was already settled, so a redelivery is a
/// no-op.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(HandledFalEvents::Table)
                    .if_not_exists()
                    .col(text(HandledFalEvents::RequestId).primary_key())
                    .col(
                        custom(HandledFalEvents::ProcessedAt, Alias::new("timestamp(3)"))
                            .default(Expr::current_timestamp()),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(HandledFalEvents::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum HandledFalEvents {
    Table,
    RequestId,
    ProcessedAt,
}
