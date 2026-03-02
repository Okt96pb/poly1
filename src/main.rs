mod config;
mod polymarket;
mod predictor;
mod risk;
mod strategy;
mod types;

use anyhow::Result;
use clap::Parser;
use config::Config;
use strategy::HedgedBot;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let cfg = Config::parse();
    let client = polymarket::PolymarketClient::new(cfg.clone())?;
    let mut bot = HedgedBot::new(cfg, client);
    bot.run().await
}
