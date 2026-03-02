use anyhow::Result;
use chrono::Utc;
use tracing::{info, warn};

use crate::config::{Config, Mode};
use crate::polymarket::PolymarketClient;
use crate::predictor::Predictor;
use crate::risk::RiskManager;
use crate::types::{Fill, Market, Position, Side};

pub struct HedgedBot {
    cfg: Config,
    client: PolymarketClient,
    predictor: Predictor,
    risk: RiskManager,
    position: Position,
    market: Option<Market>,
}

impl HedgedBot {
    pub fn new(cfg: Config, client: PolymarketClient) -> Self {
        Self {
            predictor: Predictor::new(120),
            risk: RiskManager::new(cfg.clone()),
            position: Position::default(),
            market: None,
            cfg,
            client,
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        loop {
            if self.market.is_none()
                || self
                    .market
                    .as_ref()
                    .is_some_and(|m| m.end_time <= Utc::now())
            {
                self.market = Some(self.client.find_active_btc_5m_market().await?);
                let m = self.market.as_ref().expect("market just set");
                info!("Selected market: {} ({})", m.question, m.slug);
                self.position = Position::default();
            }

            let market = self.market.clone().expect("market exists");
            let yes_book = self.client.order_book(&market.yes_token_id).await?;
            let no_book = self.client.order_book(&market.no_token_id).await?;

            let (yes_mid, no_mid) = match (yes_book.mid(), no_book.mid()) {
                (Some(y), Some(n)) => (y, n),
                _ => {
                    warn!("missing one side order book quotes, skipping tick");
                    self.sleep_tick().await;
                    continue;
                }
            };

            let yes_imbalance = imbalance(
                yes_book.best_bid.as_ref().map(|x| x.size).unwrap_or(0.0),
                yes_book.best_ask.as_ref().map(|x| x.size).unwrap_or(0.0),
            );
            let no_imbalance = imbalance(
                no_book.best_bid.as_ref().map(|x| x.size).unwrap_or(0.0),
                no_book.best_ask.as_ref().map(|x| x.size).unwrap_or(0.0),
            );

            self.predictor
                .observe(Utc::now(), yes_mid, no_mid, yes_imbalance, no_imbalance);

            if let Some(pred) = self
                .predictor
                .predict(self.cfg.prediction_horizon_sec as i64)
            {
                let edge = 1.0 - yes_mid - no_mid - 2.0 * self.cfg.taker_fee;
                info!(
                    "mid yes={:.4} no={:.4} edge={:.4} p_yes_up={:.2} p_no_up={:.2} conf={:.2} pnl={:.4}",
                    yes_mid,
                    no_mid,
                    edge,
                    pred.prob_yes_up_10s,
                    pred.prob_no_up_10s,
                    pred.confidence,
                    self.position.guaranteed_pnl(),
                );

                if self.risk.should_force_hedge(&self.position) {
                    self.force_hedge(&market).await?;
                    self.sleep_tick().await;
                    continue;
                }

                if edge > self.cfg.min_edge_per_share {
                    if pred.prob_yes_up_10s > 0.57
                        && self.risk.can_add(&self.position, self.cfg.order_size)
                    {
                        self.buy_primary_then_hedge(&market, Side::Yes).await?;
                    } else if pred.prob_no_up_10s > 0.57
                        && self.risk.can_add(&self.position, self.cfg.order_size)
                    {
                        self.buy_primary_then_hedge(&market, Side::No).await?;
                    }
                }
            }

            self.sleep_tick().await;
        }
    }

    async fn buy_primary_then_hedge(&mut self, market: &Market, primary: Side) -> Result<()> {
        let (primary_token, hedge_token) = match primary {
            Side::Yes => (&market.yes_token_id, &market.no_token_id),
            Side::No => (&market.no_token_id, &market.yes_token_id),
        };

        let primary_book = self.client.order_book(primary_token).await?;
        let primary_ask = match primary_book.best_ask {
            Some(x) => x.price,
            None => return Ok(()),
        };

        let fill_primary = self
            .execute(primary_token, primary, primary_ask, self.cfg.order_size)
            .await?;
        self.position.apply_fill(&fill_primary);

        let hedge_book = self.client.order_book(hedge_token).await?;
        let hedge_ask = match hedge_book.best_ask {
            Some(x) => x.price,
            None => return Ok(()),
        };

        let synt_cost = primary_ask + hedge_ask + 2.0 * self.cfg.taker_fee;
        if synt_cost < 1.0 - self.cfg.min_edge_per_share {
            let hedge_fill = self
                .execute(
                    hedge_token,
                    opposite(primary),
                    hedge_ask,
                    self.cfg.order_size,
                )
                .await?;
            self.position.apply_fill(&hedge_fill);
            info!("Hedged pair executed with synthetic cost {:.4}", synt_cost);
        } else {
            warn!(
                "primary filled but no hedge edge: synthetic cost {:.4} (risk-unhedged={:.2})",
                synt_cost,
                (self.position.yes_qty - self.position.no_qty).abs()
            );
        }

        Ok(())
    }

    async fn force_hedge(&mut self, market: &Market) -> Result<()> {
        let imbalance_qty = (self.position.yes_qty - self.position.no_qty)
            .abs()
            .min(self.cfg.order_size);
        if imbalance_qty <= 0.0 {
            return Ok(());
        }

        if self.position.yes_qty > self.position.no_qty {
            let ob = self.client.order_book(&market.no_token_id).await?;
            if let Some(ask) = ob.best_ask {
                let fill = self
                    .execute(&market.no_token_id, Side::No, ask.price, imbalance_qty)
                    .await?;
                self.position.apply_fill(&fill);
                warn!("Forced hedge on NO side, qty {:.2}", imbalance_qty);
            }
        } else {
            let ob = self.client.order_book(&market.yes_token_id).await?;
            if let Some(ask) = ob.best_ask {
                let fill = self
                    .execute(&market.yes_token_id, Side::Yes, ask.price, imbalance_qty)
                    .await?;
                self.position.apply_fill(&fill);
                warn!("Forced hedge on YES side, qty {:.2}", imbalance_qty);
            }
        }

        Ok(())
    }

    async fn execute(&self, token_id: &str, side: Side, price: f64, size: f64) -> Result<Fill> {
        match self.cfg.mode {
            Mode::Paper => Ok(Fill {
                side,
                token_id: token_id.to_string(),
                size,
                price,
                ts: Utc::now(),
            }),
            Mode::Live => {
                self.client
                    .place_live_order(token_id, side, price, size)
                    .await
            }
        }
    }

    async fn sleep_tick(&self) {
        tokio::time::sleep(std::time::Duration::from_secs_f64(
            self.cfg.poll_interval_sec,
        ))
        .await;
    }
}

fn imbalance(bid_size: f64, ask_size: f64) -> f64 {
    let d = bid_size + ask_size;
    if d <= 1e-9 {
        return 0.0;
    }
    (bid_size - ask_size) / d
}

fn opposite(side: Side) -> Side {
    match side {
        Side::Yes => Side::No,
        Side::No => Side::Yes,
    }
}
