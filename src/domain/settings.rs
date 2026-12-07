use crate::service::{
    aws::s3::{AwsS3, AwsSettings},
    fal_ai::fal_client::{FalAiClient, FalAiSettings},
    meta::MetaConversionApiClient,
    redis::{RedisCacheDriver, RedisSettings},
    stripe::{StripeClient, StripeSettings},
};
use loco_rs::{app::AppContext, Error, Result};
use serde::Deserialize;

use super::website::WebsiteBasicInfo;
use crate::domain::website::Website;

#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    pub website: WebsiteBasicInfo,
    pub aws: AwsSettings,
    pub fal_ai: FalAiSettings,
    pub stripe: StripeSettings,
    pub redis: RedisSettings,
    /// A config without it gets the SolidJS studio.
    #[serde(default)]
    pub dashboard: DashboardSettings,
}

/// Which app answers `/studio`.
#[derive(Debug, Clone, Deserialize)]
pub struct DashboardSettings {
    pub kind: DashboardKind,
    /// Where `npm run build` in frontendv2 puts the SolidJS studio.
    pub spa_dir: String,
}
impl Default for DashboardSettings {
    fn default() -> Self {
        Self {
            kind: DashboardKind::Spa,
            spa_dir: "frontendv2/dist".to_string(),
        }
    }
}
impl DashboardSettings {
    /// For `Hooks::routes`, which cannot return an error. A broken `settings`
    /// section still stops the app: the initializers read it as well.
    pub fn load(ctx: &AppContext) -> Self {
        Settings::init(ctx)
            .map(|settings| settings.dashboard)
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DashboardKind {
    /// The SolidJS studio (`frontendv2`), served from `spa_dir` by `initializers::studio`.
    Spa,
    /// The server-rendered dashboard in `controllers::dashboard`, kept as a
    /// fallback (`DASHBOARD=tera`) until it is removed.
    Tera,
}
impl Settings {
    /// The `settings` section of the config. An error when it is missing or
    /// does not match, so the app does not start without it.
    pub fn init(ctx: &AppContext) -> Result<Self> {
        let settings = ctx
            .config
            .settings
            .clone()
            .ok_or_else(|| Error::string("the config has no `settings` section"))?;
        serde_json::from_value(settings)
            .map_err(|err| Error::Message(format!("invalid `settings` in the config: {err}")))
    }
    pub async fn redis(&self) -> Result<RedisCacheDriver> {
        RedisCacheDriver::new(&self.redis)
            .await
            .map_err(|err| Error::Message(format!("could not connect to Redis: {err}")))
    }
    pub async fn stripe(&self) -> StripeClient {
        StripeClient::new(&self.stripe)
    }
    pub async fn aws_s3(&self) -> AwsS3 {
        AwsS3::new(&self.aws).await
    }
    pub fn fal_ai(&self) -> FalAiClient {
        FalAiClient::new(&self.fal_ai)
    }
    pub fn meta_conversion_api(&self) -> MetaConversionApiClient {
        MetaConversionApiClient::new(&self.website.meta_pixel)
    }
    pub async fn website(&self, ctx: &AppContext) -> Result<Website> {
        Website::init(self, ctx).await
    }
}
