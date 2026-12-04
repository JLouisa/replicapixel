use sea_orm::entity::prelude::*;

pub use super::_entities::handled_fal_events::{ActiveModel, Entity, Model};

// Nothing records fal events here any more: webhooks are settled once by
// conditional updates (see `domain_services::settlement`). The table stays
// until it is dropped from the schema.
#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}
