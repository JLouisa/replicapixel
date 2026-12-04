use async_trait::async_trait;
use axum::{Extension, Router as AxumRouter};
use loco_rs::{
    app::{AppContext, Initializer},
    Result,
};

use crate::domain::settings::Settings;
use crate::domain::web_images;

#[allow(clippy::module_name_repetitions)]
pub struct Website;

#[async_trait]
impl Initializer for Website {
    fn name(&self) -> String {
        "website".to_string()
    }

    async fn before_run(&self, _ctx: &AppContext) -> Result<()> {
        // Picks CloudFront, S3 or the repo copy for website images, now and
        // every 12 hours.
        web_images::spawn_source_checks();
        Ok(())
    }

    async fn after_routes(&self, router: AxumRouter, ctx: &AppContext) -> Result<AxumRouter> {
        let website = Settings::init(ctx)?.website(ctx).await?;
        let router = router.layer(Extension(website));
        Ok(router)
    }
}
