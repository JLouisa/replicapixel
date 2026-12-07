use async_trait::async_trait;
use axum::{
    http::{header, HeaderValue},
    Router as AxumRouter,
};
use loco_rs::{
    app::{AppContext, Initializer},
    Error, Result,
};
use std::path::Path;
use tower::ServiceBuilder;
use tower_http::{
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

use crate::{
    controllers::dashboard::routes::Dashboard,
    domain::settings::{DashboardKind, DashboardSettings},
};

/// Serves the SolidJS studio (`frontendv2`, built into `settings.dashboard.spa_dir`)
/// at `/studio` when `settings.dashboard.kind` is `spa`. `App::routes` then
/// leaves out the Tera dashboard, which uses the same paths.
pub struct Studio;

#[async_trait]
impl Initializer for Studio {
    fn name(&self) -> String {
        "studio".to_string()
    }

    async fn after_routes(&self, router: AxumRouter, ctx: &AppContext) -> Result<AxumRouter> {
        // The same reading as `App::routes`, which left out the Tera dashboard.
        let dashboard = DashboardSettings::load(ctx);
        if dashboard.kind != DashboardKind::Spa {
            return Ok(router);
        }
        let dir = Path::new(&dashboard.spa_dir);
        let index = dir.join("index.html");
        if !index.is_file() {
            return Err(Error::Message(format!(
                "settings.dashboard.kind is `spa` but {} does not exist: \
                 build the studio with `npm run build` in frontendv2",
                index.display()
            )));
        }
        // Deep links such as /studio/album/deleted get index.html, and the app
        // routes them in the browser. `no-cache`: after a rebuild, a cached
        // index.html would point at asset files that no longer exist.
        let studio = ServiceBuilder::new()
            .layer(SetResponseHeaderLayer::if_not_present(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache"),
            ))
            .service(ServeDir::new(dir).fallback(ServeFile::new(&index)));
        tracing::info!(dir = %dir.display(), "the SolidJS studio answers {}", Dashboard::BASE);
        Ok(router.nest_service(Dashboard::BASE, studio))
    }
}
