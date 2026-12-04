use async_trait::async_trait;
use axum::Router as AxumRouter;
use loco_rs::{
    app::{AppContext, Initializer},
    Result,
};
use std::time::Duration;
use tokio::time::{interval_at, Instant, MissedTickBehavior};

use crate::tasks::settle_stuck::{sweep, DEFAULT_DAYS};

/// How often the web server looks for stuck generations.
const EVERY: Duration = Duration::from_secs(5 * 60);
/// The first look, a little after the server starts (it catches up on
/// anything a restart left stuck).
const FIRST_AFTER: Duration = Duration::from_secs(60);

/// Runs the `settle_stuck` sweep every five minutes in the web server, as a
/// background task: one run at a time, without blocking requests.
pub struct SettleStuck;

#[async_trait]
impl Initializer for SettleStuck {
    fn name(&self) -> String {
        "settle_stuck".to_string()
    }

    // Started with the routes, so only server processes sweep, not workers.
    async fn after_routes(&self, router: AxumRouter, ctx: &AppContext) -> Result<AxumRouter> {
        let ctx = ctx.clone();
        tokio::spawn(async move {
            let mut ticks = interval_at(Instant::now() + FIRST_AFTER, EVERY);
            ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                ticks.tick().await;
                if let Err(err) = sweep(&ctx, DEFAULT_DAYS).await {
                    tracing::error!(error = %err, "settling stuck generations failed");
                }
            }
        });
        Ok(router)
    }
}
