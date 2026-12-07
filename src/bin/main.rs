// main returns Loco's Result, whose Error is large; allowed as in src/lib.rs.
#![allow(clippy::result_large_err)]
use loco_rs::cli;
use migration::Migrator;
use replicapixel::app::App;

#[tokio::main]
async fn main() -> loco_rs::Result<()> {
    dotenvy::dotenv().ok();
    cli::main::<App, Migrator>().await
}
