//! Postgres enum types, created by the migration of the first table that uses
//! them. A database built before these migrations (by Prisma) already has
//! them, so a type is only created when it is missing; tables (`if_not_exists`
//! in `table_auto_tz`) and indexes (`.if_not_exists()`) work the same way.
use sea_orm_migration::prelude::{extension::postgres::Type, *};
use sea_orm_migration::sea_orm::{ConnectionTrait, Statement};

pub async fn create_enum(
    manager: &SchemaManager<'_>,
    name: &str,
    values: &[&str],
) -> Result<(), DbErr> {
    let db = manager.get_connection();
    let existing = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            "SELECT 1 FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace \
             WHERE n.nspname = current_schema() AND t.typname = $1",
            [name.into()],
        ))
        .await?;
    if existing.is_some() {
        return Ok(());
    }
    manager
        .create_type(
            Type::create()
                .as_enum(Alias::new(name))
                .values(values.iter().map(|value| Alias::new(*value)))
                .to_owned(),
        )
        .await
}

pub async fn drop_enums(manager: &SchemaManager<'_>, names: &[&str]) -> Result<(), DbErr> {
    for name in names {
        manager
            .drop_type(Type::drop().if_exists().name(Alias::new(*name)).to_owned())
            .await?;
    }
    Ok(())
}
