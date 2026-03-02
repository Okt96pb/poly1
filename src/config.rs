use clap::{Parser, ValueEnum};

#[derive(Debug, Clone, ValueEnum)]
pub enum Mode {
    Paper,
    Live,
}

#[derive(Debug, Clone, Parser)]
#[command(author, version, about = "Polymarket BTC 5m hedging bot")]
pub struct Config {
    #[arg(long, default_value = "https://gamma-api.polymarket.com")]
    pub gamma_api: String,

    #[arg(long, default_value = "https://clob.polymarket.com")]
    pub clob_api: String,

    #[arg(long, default_value = "BTC")]
    pub market_keyword: String,

    #[arg(long, default_value_t = 10)]
    pub prediction_horizon_sec: u64,

    #[arg(long, default_value_t = 0.005)]
    pub min_edge_per_share: f64,

    #[arg(long, default_value_t = 0.002)]
    pub taker_fee: f64,

    #[arg(long, default_value_t = 20.0)]
    pub order_size: f64,

    #[arg(long, default_value_t = 200.0)]
    pub max_total_shares: f64,

    #[arg(long, default_value_t = 50.0)]
    pub max_unhedged_shares: f64,

    #[arg(long, default_value_t = 3.0)]
    pub poll_interval_sec: f64,

    #[arg(long, default_value_t = 120)]
    pub max_market_seconds_to_expiry: i64,

    #[arg(long, value_enum, default_value_t = Mode::Paper)]
    pub mode: Mode,

    #[arg(long, env = "POLYMARKET_API_KEY")]
    pub api_key: Option<String>,

    #[arg(long, env = "POLYMARKET_API_SECRET")]
    pub api_secret: Option<String>,

    #[arg(long, env = "POLYMARKET_API_PASSPHRASE")]
    pub api_passphrase: Option<String>,
}
