use sea_orm_migration::{prelude::*, schema::*};

use crate::enums::{create_enum, drop_enums};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        create_enum(manager, "account", &["Website", "Google", "Github"]).await?;
        create_enum(manager, "role", &["Admin", "User"]).await?;

        // No created_at/updated_at on users, so no table_auto_tz.
        manager
            .create_table(
                Table::create()
                    .table(Users::Table)
                    .if_not_exists()
                    .col(pk_auto(Users::Id))
                    .col(uuid(Users::Pid).unique_key())
                    .col(string_len(Users::Email, 255).unique_key())
                    .col(string_len(Users::Password, 255))
                    .col(string_len(Users::ApiKey, 255).unique_key())
                    .col(string_len(Users::Name, 255))
                    .col(string_len_null(Users::StripeCustomerId, 255))
                    .col(string_len_null(Users::ResetToken, 255))
                    .col(timestamp_with_time_zone_null(Users::ResetSentAt))
                    .col(string_len_null(Users::EmailVerificationToken, 255))
                    .col(timestamp_with_time_zone_null(
                        Users::EmailVerificationSentAt,
                    ))
                    .col(timestamp_with_time_zone_null(Users::EmailVerifiedAt))
                    .col(string_len_null(Users::MagicLinkToken, 255))
                    .col(timestamp_with_time_zone_null(Users::MagicLinkExpiration))
                    .col(string_len_null(Users::Picture, 255))
                    .col(custom(Users::Account, Alias::new("account")).default("Website"))
                    .col(custom(Users::Role, Alias::new("role")).default("User"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx-users-pid")
                    .table(Users::Table)
                    .col(Users::Pid)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx-users-email")
                    .table(Users::Table)
                    .col(Users::Email)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Users::Table).to_owned())
            .await?;
        drop_enums(manager, &["account", "role"]).await
    }
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "Users")]
    Table,
    Id,
    Pid,
    Email,
    Password,
    ApiKey,
    Name,
    StripeCustomerId,
    ResetToken,
    ResetSentAt,
    EmailVerificationToken,
    EmailVerificationSentAt,
    EmailVerifiedAt,
    #[sea_orm(iden = "magicLink_token")]
    MagicLinkToken,
    #[sea_orm(iden = "magicLink_expiration")]
    MagicLinkExpiration,
    Picture,
    Account,
    Role,
}
