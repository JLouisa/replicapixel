use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // loco-oauth2's sessions table: its timestamps are without time zone,
        // so no table_auto_tz.
        manager
            .create_table(
                Table::create()
                    .table(OAuth2Sessions::Table)
                    .if_not_exists()
                    .col(pk_auto(OAuth2Sessions::Id))
                    .col(integer(OAuth2Sessions::UserId))
                    .col(string_len(OAuth2Sessions::SessionId, 255))
                    .col(timestamp_with_time_zone(OAuth2Sessions::ExpiresAt))
                    .col(
                        custom(OAuth2Sessions::CreatedAt, Alias::new("timestamp(3)"))
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        custom(OAuth2Sessions::UpdatedAt, Alias::new("timestamp(3)"))
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("o_auth2_sessions_user_id_fkey")
                            .from(OAuth2Sessions::Table, OAuth2Sessions::UserId)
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
                    .name("idx-oauth2-session_id")
                    .table(OAuth2Sessions::Table)
                    .col(OAuth2Sessions::SessionId)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(OAuth2Sessions::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum OAuth2Sessions {
    #[sea_orm(iden = "o_auth2_sessions")]
    Table,
    Id,
    UserId,
    SessionId,
    ExpiresAt,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
}
