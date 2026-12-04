#![allow(elided_lifetimes_in_paths)]
#![allow(clippy::wildcard_imports)]
pub use sea_orm_migration::prelude::*;
// mod m20220101_000001_users;
// mod m20250401_004001_training_models;
mod m20261204_000001_website_image_keys;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            // Box::new(m20220101_000001_users::Migration),
            // Box::new(m20250401_004001_training_models::Migration),
            Box::new(m20261204_000001_website_image_keys::Migration),
            // inject-above (do not remove this comment)
        ]
    }
}
