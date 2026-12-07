use crate::domain::settings::{DashboardKind, DashboardSettings, Settings};
use crate::middleware::cookie::CookieConsentLayer;
use crate::views;
#[allow(unused_imports)]
use crate::{
    controllers, initializers, models::_entities::users, tasks, workers::downloader::DownloadWorker,
};
use async_trait::async_trait;
use axum::Router as AxumRouter;
use loco_rs::{
    app::{AppContext, Hooks, Initializer},
    bgworker::{BackgroundWorker, Queue},
    boot::{create_app, BootResult, StartMode},
    config::Config,
    controller::AppRoutes,
    db::truncate_table,
    environment::Environment,
    task::Tasks,
    Result,
};
use migration::Migrator;
use sea_orm::ConnectionTrait;
use std::path::Path;

pub struct App;
#[async_trait]
impl Hooks for App {
    fn app_name() -> &'static str {
        env!("CARGO_CRATE_NAME")
    }

    fn app_version() -> String {
        format!(
            "{} ({})",
            env!("CARGO_PKG_VERSION"),
            option_env!("BUILD_SHA")
                .or(option_env!("GITHUB_SHA"))
                .unwrap_or("dev")
        )
    }

    async fn boot(
        mode: StartMode,
        environment: &Environment,
        config: Config,
    ) -> Result<BootResult> {
        create_app::<Self, Migrator>(mode, environment, config).await
    }

    async fn initializers(_ctx: &AppContext) -> Result<Vec<Box<dyn Initializer>>> {
        Ok(vec![
            Box::new(initializers::view_engine::ViewEngineInitializer),
            Box::new(initializers::website::Website),
            Box::new(initializers::s3::S3),
            Box::new(initializers::fal_client::FalAi),
            Box::new(initializers::meta_client::MetaConversionApi),
            Box::new(initializers::stripe::Stripe),
            Box::new(initializers::redis::RedisClient),
            Box::new(initializers::axum_session::AxumSessionInitializer),
            Box::new(initializers::oauth2::OAuth2StoreInitializer),
            Box::new(initializers::settle_stuck::SettleStuck),
            Box::new(initializers::studio::Studio),
        ])
    }

    fn routes(ctx: &AppContext) -> AppRoutes {
        let mut routes = AppRoutes::with_default_routes()
            .add_route(controllers::video::routes())
            .add_route(controllers::other::routes())
            .add_route(controllers::starter::routes())
            .add_route(controllers::packs::routes())
            .add_route(controllers::settings::routes())
            .add_route(controllers::features::routes())
            .add_route(controllers::oauth2::routes())
            .add_route(controllers::payment::routes().layer(CookieConsentLayer::new()))
            .add_route(controllers::images::routes())
            .add_route(controllers::home::routes().layer(CookieConsentLayer::new()))
            .add_route(controllers::training_models::routes())
            .add_route(controllers::webhooks::routes())
            .add_route(controllers::api_v2::routes())
            .add_route(controllers::policy::routes())
            .add_route(controllers::auth::routes().layer(CookieConsentLayer::new()));

        // `/studio` is either this or the SolidJS studio (initializers::studio).
        if DashboardSettings::load(ctx).kind == DashboardKind::Tera {
            routes =
                routes.add_route(controllers::dashboard::routes().layer(CookieConsentLayer::new()));
        }
        if cfg!(debug_assertions) {
            routes = routes.add_route(controllers::admin::routes());
        }
        routes
    }

    /// URLs no route matches get the 404 page with status 404 (JSON under
    /// /api). This runs after Loco's middlewares, so it replaces their
    /// fallback: an empty 404 in production, a page with status 200 elsewhere.
    async fn after_routes(router: AxumRouter, _ctx: &AppContext) -> Result<AxumRouter> {
        Ok(router.fallback(views::not_found::fallback))
    }

    async fn connect_workers(ctx: &AppContext, queue: &Queue) -> Result<()> {
        queue
            .register(crate::workers::meta_worker::MetaConversionApiWorker::build(
                ctx,
            ))
            .await?;
        queue.register(DownloadWorker::build(ctx)).await?;
        queue
            .register(crate::workers::image_copy::ImageCopyWorker::build(ctx))
            .await?;
        Ok(())
    }

    fn register_tasks(tasks: &mut Tasks) {
        tasks.register(tasks::settle_stuck::SettleStuck);
        // tasks-inject (do not remove)
    }
    async fn truncate(ctx: &AppContext) -> Result<()> {
        truncate_table(&ctx.db, users::Entity).await?;
        Ok(())
    }
    /// SQL fixtures, as Loco's YAML seeding cannot reset the id sequence of
    /// a quoted table name like "Users". Rows that already exist are kept.
    async fn seed(ctx: &AppContext, base: &Path) -> Result<()> {
        // Plans, packs and their translations, which the site needs to work.
        let mut files = vec!["reference_data.sql"];
        // Test users with a published password hash: never in production.
        if ctx.environment != Environment::Production {
            files.push("users.sql");
        }
        for file in files {
            let sql = std::fs::read_to_string(base.join(file))?;
            ctx.db.execute_unprepared(&sql).await?;
        }
        Ok(())
    }

    async fn after_context(ctx: AppContext) -> Result<AppContext> {
        use loco_rs::cache;
        use loco_rs::storage;
        use loco_rs::storage::drivers::aws;
        use loco_rs::storage::{
            drivers::StoreDriver, strategies, strategies::StorageStrategy, Storage,
        };
        use std::collections::BTreeMap;

        let aws_settings = Settings::init(&ctx)?.aws;
        let credential = aws::Credential {
            key_id: aws_settings.access_key_id.to_string(),
            secret_key: aws_settings.secret_access_key.to_string(),
            token: None,
        };
        let aws_driver = aws::with_credentials(
            &aws_settings.s3.bucket_name,
            &aws_settings.s3.region,
            credential,
        )?;
        // let aws_store: Box<dyn storage::drivers::StoreDriver> = Box::new(aws_init);

        let local_driver = storage::drivers::local::new_with_prefix("storage").unwrap();

        let mut backends: BTreeMap<String, Box<dyn StoreDriver>> = BTreeMap::new();
        backends.insert("default".to_string(), local_driver);
        backends.insert("aws".to_string(), aws_driver);

        let strategy: Box<dyn StorageStrategy> =
            Box::new(strategies::single::SingleStrategy::new("default"));

        let storage = Storage::new(backends, strategy);

        Ok(AppContext {
            cache: cache::Cache::new(cache::drivers::inmem::new()).into(),
            storage: storage.into(),
            ..ctx
        })
    }
}
