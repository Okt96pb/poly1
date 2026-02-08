mod config;
mod models;
mod polymarket;
mod predictor;
mod strategy;

use crate::config::Config;
use crate::models::{Quote, Side};
use crate::polymarket::{PolymarketClient, hedge_side};
use crate::predictor::RsiDivergencePredictor;
use crate::strategy::Strategy;
use anyhow::Result;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::time::{Duration, Instant, sleep};

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::from_env();
    let client = PolymarketClient::new(config.gamma_api_url.clone(), config.clob_api_url.clone());
    let mut predictor =
        RsiDivergencePredictor::new(config.rsi_period, config.rsi_divergence_lookback);
    let strategy = Strategy::new(config.clone());

    let market = if config.market_id.is_empty() {
        let slug = current_market_slug(&config.market_slug_prefix, config.market_interval_secs)?;
        client.find_market_by_slug(&slug).await?
    } else {
        crate::models::Market {
            market_id: config.market_id.clone(),
            yes_token_id: config.yes_token_id.clone(),
            no_token_id: config.no_token_id.clone(),
            question: config.market_query.clone(),
            active: true,
            slug: config.market_slug_prefix.clone(),
        }
    };

    println!("Starting bot on market: {:?}", market);

    let mut last_prediction: Option<(Side, Instant)> = None;
    let mut position_yes = 0.0;
    let mut position_no = 0.0;
    let mut last_sample = Instant::now();
    let mut stats = StrategyStats::default();

    loop {
        let quote = client
            .get_quote(&market.yes_token_id, &market.no_token_id)
            .await?;

        if last_sample.elapsed() >= Duration::from_secs(config.signal_timeframe_secs) {
            last_sample = Instant::now();
            if let Some(prediction) = predictor.update(quote) {
                stats.record_signal(quote, prediction);
                let order = strategy.directional_order(quote, prediction);
                if within_risk_limits(
                    &config,
                    &mut position_yes,
                    &mut position_no,
                    order.side,
                    order.shares,
                    order.price,
                ) {
                    client.place_order(order).await?;
                    sleep(Duration::from_millis(config.execution_latency_ms)).await;
                    last_prediction = Some((prediction.favored, Instant::now()));
                }
            }
        }

        stats.evaluate(&config, quote);

        if let Some((favored, timestamp)) = last_prediction {
            if timestamp.elapsed() >= Duration::from_millis(config.hedge_delay_ms) {
                let hedge_quote = client
                    .get_quote(&market.yes_token_id, &market.no_token_id)
                    .await?;
                let hedge_order = strategy.hedge_order(hedge_quote, hedge_side(favored));
                if within_risk_limits(
                    &config,
                    &mut position_yes,
                    &mut position_no,
                    hedge_order.side,
                    hedge_order.shares,
                    hedge_order.price,
                ) {
                    client.place_order(hedge_order).await?;
                    sleep(Duration::from_millis(config.execution_latency_ms)).await;
                    last_prediction = None;
                }
            }
        }

        sleep(Duration::from_millis(config.poll_interval_ms)).await;
    }
}

fn current_market_slug(prefix: &str, interval_secs: u64) -> Result<String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|err| anyhow::anyhow!("time error: {err}"))?
        .as_secs();
    let aligned = (now / interval_secs) * interval_secs;
    Ok(format!("{prefix}-{aligned}"))
}

fn within_risk_limits(
    config: &Config,
    position_yes: &mut f64,
    position_no: &mut f64,
    side: Side,
    shares: f64,
    price: f64,
) -> bool {
    let (next_yes, next_no) = match side {
        Side::Yes => (*position_yes + shares, *position_no),
        Side::No => (*position_yes, *position_no + shares),
    };
    let max_position = next_yes.max(next_no);
    let notional = (next_yes + next_no) * price;

    if max_position > config.max_position_shares {
        return false;
    }
    if notional > config.max_notional_usd {
        return false;
    }

    *position_yes = next_yes;
    *position_no = next_no;
    true
}

#[derive(Debug, Default)]
struct StrategyStats {
    total_signals: u64,
    bullish_signals: u64,
    bearish_signals: u64,
    evaluated_signals: u64,
    wins: u64,
    last_signal: Option<SignalSnapshot>,
    last_log: Option<Instant>,
}

#[derive(Debug, Clone, Copy)]
struct SignalSnapshot {
    side: Side,
    entry_mid: f64,
    timestamp: Instant,
}

impl StrategyStats {
    fn record_signal(&mut self, quote: Quote, prediction: crate::models::Prediction) {
        self.total_signals += 1;
        match prediction.favored {
            Side::Yes => self.bullish_signals += 1,
            Side::No => self.bearish_signals += 1,
        }
        let entry_mid = (quote.yes_bid + quote.yes_ask) / 2.0;
        self.last_signal = Some(SignalSnapshot {
            side: prediction.favored,
            entry_mid,
            timestamp: Instant::now(),
        });
    }

    fn evaluate(&mut self, config: &Config, quote: Quote) {
        let Some(snapshot) = self.last_signal else {
            self.maybe_log();
            return;
        };
        if snapshot.timestamp.elapsed() < Duration::from_secs(config.evaluation_window_secs) {
            self.maybe_log();
            return;
        }

        let current_mid = (quote.yes_bid + quote.yes_ask) / 2.0;
        let delta = current_mid - snapshot.entry_mid;
        let win = match snapshot.side {
            Side::Yes => delta > 0.0,
            Side::No => delta < 0.0,
        };
        self.evaluated_signals += 1;
        if win {
            self.wins += 1;
        }
        self.last_signal = None;
        self.maybe_log();
    }

    fn maybe_log(&mut self) {
        let now = Instant::now();
        if let Some(last_log) = self.last_log {
            if now.duration_since(last_log) < Duration::from_secs(10) {
                return;
            }
        }
        self.last_log = Some(now);
        let win_rate = if self.evaluated_signals == 0 {
            0.0
        } else {
            (self.wins as f64 / self.evaluated_signals as f64) * 100.0
        };
        println!(
            "Signals: total={} bullish={} bearish={} evaluated={} wins={} win_rate={:.1}%",
            self.total_signals,
            self.bullish_signals,
            self.bearish_signals,
            self.evaluated_signals,
            self.wins,
            win_rate
        );
    }
}
