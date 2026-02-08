use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub gamma_api_url: String,
    pub clob_api_url: String,
    pub market_query: String,
    pub market_id: String,
    pub yes_token_id: String,
    pub no_token_id: String,
    pub market_slug_prefix: String,
    pub market_interval_secs: u64,
    pub order_size_shares: f64,
    pub fee_bps: f64,
    pub rsi_period: usize,
    pub rsi_divergence_lookback: usize,
    pub signal_timeframe_secs: u64,
    pub evaluation_window_secs: u64,
    pub execution_latency_ms: u64,
    pub hedge_delay_ms: u64,
    pub poll_interval_ms: u64,
    pub max_position_shares: f64,
    pub max_notional_usd: f64,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            gamma_api_url: std::env::var("GAMMA_API_URL")
                .unwrap_or_else(|_| "https://gamma-api.polymarket.com".to_string()),
            clob_api_url: std::env::var("CLOB_API_URL")
                .unwrap_or_else(|_| "https://clob.polymarket.com".to_string()),
            market_query: std::env::var("MARKET_QUERY").unwrap_or_else(|_| "BTC 15m".to_string()),
            market_id: std::env::var("MARKET_ID").unwrap_or_default(),
            yes_token_id: std::env::var("YES_TOKEN_ID").unwrap_or_else(|_| "YES_TOKEN".to_string()),
            no_token_id: std::env::var("NO_TOKEN_ID").unwrap_or_else(|_| "NO_TOKEN".to_string()),
            market_slug_prefix: std::env::var("MARKET_SLUG_PREFIX")
                .unwrap_or_else(|_| "btc-updown-15m".to_string()),
            market_interval_secs: env_u64("MARKET_INTERVAL_SECS", 900),
            order_size_shares: env_f64("ORDER_SIZE_SHARES", 10.0),
            fee_bps: env_f64("FEE_BPS", 2.0),
            rsi_period: env_usize("RSI_PERIOD", 14),
            rsi_divergence_lookback: env_usize("RSI_DIVERGENCE_LOOKBACK", 10),
            signal_timeframe_secs: env_u64("SIGNAL_TIMEFRAME_SECS", 5),
            evaluation_window_secs: env_u64("EVALUATION_WINDOW_SECS", 5),
            execution_latency_ms: env_u64("EXECUTION_LATENCY_MS", 500),
            hedge_delay_ms: env_u64("HEDGE_DELAY_MS", 2_000),
            poll_interval_ms: env_u64("POLL_INTERVAL_MS", 250),
            max_position_shares: env_f64("MAX_POSITION_SHARES", 50.0),
            max_notional_usd: env_f64("MAX_NOTIONAL_USD", 50.0),
        }
    }
}

fn env_f64(key: &str, default_value: f64) -> f64 {
    std::env::var(key)
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(default_value)
}

fn env_u64(key: &str, default_value: u64) -> u64 {
    std::env::var(key)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(default_value)
}

fn env_usize(key: &str, default_value: usize) -> usize {
    std::env::var(key)
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(default_value)
}
