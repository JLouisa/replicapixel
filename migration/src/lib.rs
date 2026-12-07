#![allow(elided_lifetimes_in_paths)]
#![allow(clippy::wildcard_imports)]
pub use sea_orm_migration::prelude::*;
mod enums;

mod m20220101_000001_users;
mod m20250401_004001_training_models;
mod m20250716_000001_create_user_credits;
mod m20250716_000002_create_user_settings;
mod m20250716_000003_create_o_auth2_sessions;
mod m20250716_000004_create_plans;
mod m20250716_000005_create_plans_translations;
mod m20250716_000006_create_packs;
mod m20250716_000007_create_packs_translations;
mod m20250716_000008_create_images;
mod m20250716_000009_create_videos;
mod m20250716_000010_create_transactions;
mod m20250716_000011_create_feature_requests;
mod m20250716_000012_create_feature_votes;
mod m20250716_000013_create_notifications;
mod m20250716_000014_create_handled_stripe_events;
mod m20250716_000015_create_handled_fal_events;
mod m20261204_000001_website_image_keys;
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20220101_000001_users::Migration),
            Box::new(m20250401_004001_training_models::Migration),
            Box::new(m20250716_000001_create_user_credits::Migration),
            Box::new(m20250716_000002_create_user_settings::Migration),
            Box::new(m20250716_000003_create_o_auth2_sessions::Migration),
            Box::new(m20250716_000004_create_plans::Migration),
            Box::new(m20250716_000005_create_plans_translations::Migration),
            Box::new(m20250716_000006_create_packs::Migration),
            Box::new(m20250716_000007_create_packs_translations::Migration),
            Box::new(m20250716_000008_create_images::Migration),
            Box::new(m20250716_000009_create_videos::Migration),
            Box::new(m20250716_000010_create_transactions::Migration),
            Box::new(m20250716_000011_create_feature_requests::Migration),
            Box::new(m20250716_000012_create_feature_votes::Migration),
            Box::new(m20250716_000013_create_notifications::Migration),
            Box::new(m20250716_000014_create_handled_stripe_events::Migration),
            Box::new(m20250716_000015_create_handled_fal_events::Migration),
            Box::new(m20261204_000001_website_image_keys::Migration),
            // inject-above (do not remove this comment)
        ]
    }
}
