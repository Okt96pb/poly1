use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::Client;
use serde::Deserialize;
use serde_json::json;

use crate::config::Config;
use crate::types::{BookSide, Fill, Market, OrderBook, Side};

#[derive(Clone)]
pub struct PolymarketClient {
    http: Client,
    cfg: Config,
}

impl PolymarketClient {
    pub fn new(cfg: Config) -> Result<Self> {
        let http = Client::builder().build()?;
        Ok(Self { http, cfg })
    }

    pub async fn find_active_btc_5m_market(&self) -> Result<Market> {
        let url = format!(
            "{}/markets?active=true&closed=false&limit=200",
            self.cfg.gamma_api
        );

        let markets: Vec<GammaMarket> = self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("failed to decode gamma markets response")?;

        let now = Utc::now();

        let candidate = markets
            .into_iter()
            .filter(|m| {
                let q = m.question.to_lowercase();
                q.contains(&self.cfg.market_keyword.to_lowercase())
                    && (q.contains("5m") || q.contains("5 min") || q.contains("5-minute"))
            })
            .filter_map(|m| {
                let end = DateTime::parse_from_rfc3339(&m.end_date)
                    .ok()?
                    .with_timezone(&Utc);
                if end <= now {
                    return None;
                }
                let secs_to_expiry = (end - now).num_seconds();
                if secs_to_expiry > self.cfg.max_market_seconds_to_expiry {
                    return None;
                }
                let yes = m
                    .tokens
                    .iter()
                    .find(|t| t.outcome.eq_ignore_ascii_case("yes"))?;
                let no = m
                    .tokens
                    .iter()
                    .find(|t| t.outcome.eq_ignore_ascii_case("no"))?;
                Some(Market {
                    slug: m.slug,
                    question: m.question,
                    yes_token_id: yes.token_id.clone(),
                    no_token_id: no.token_id.clone(),
                    end_time: end,
                })
            })
            .min_by_key(|m| (m.end_time - now).num_seconds());

        candidate.ok_or_else(|| anyhow!("no active BTC 5m market found"))
    }

    pub async fn order_book(&self, token_id: &str) -> Result<OrderBook> {
        let url = format!("{}/book?token_id={}", self.cfg.clob_api, token_id);
        let ob: ClobBook = self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("failed to decode CLOB orderbook")?;

        Ok(OrderBook {
            token_id: token_id.to_string(),
            best_bid: ob.bids.first().map(|l| BookSide {
                price: l.price,
                size: l.size,
            }),
            best_ask: ob.asks.first().map(|l| BookSide {
                price: l.price,
                size: l.size,
            }),
            ts: Utc::now(),
        })
    }

    pub async fn place_live_order(
        &self,
        token_id: &str,
        side: Side,
        price: f64,
        size: f64,
    ) -> Result<Fill> {
        let api_key = self
            .cfg
            .api_key
            .as_ref()
            .ok_or_else(|| anyhow!("POLYMARKET_API_KEY is required in live mode"))?;
        let api_secret = self
            .cfg
            .api_secret
            .as_ref()
            .ok_or_else(|| anyhow!("POLYMARKET_API_SECRET is required in live mode"))?;
        let passphrase = self
            .cfg
            .api_passphrase
            .as_ref()
            .ok_or_else(|| anyhow!("POLYMARKET_API_PASSPHRASE is required in live mode"))?;

        let mut headers = HeaderMap::new();
        headers.insert("POLY_API_KEY", HeaderValue::from_str(api_key)?);
        headers.insert("POLY_API_SECRET", HeaderValue::from_str(api_secret)?);
        headers.insert("POLY_PASSPHRASE", HeaderValue::from_str(passphrase)?);

        let body = json!({
            "token_id": token_id,
            "side": match side {
                Side::Yes => "BUY",
                Side::No => "BUY",
            },
            "price": price,
            "size": size,
            "time_in_force": "IOC"
        });

        let _resp = self
            .http
            .post(format!("{}/orders", self.cfg.clob_api))
            .headers(headers)
            .json(&body)
            .send()
            .await?
            .error_for_status()?;

        Ok(Fill {
            side,
            token_id: token_id.to_string(),
            size,
            price,
            ts: Utc::now(),
        })
    }
}

#[derive(Debug, Deserialize)]
struct GammaMarket {
    slug: String,
    question: String,
    #[serde(rename = "endDate")]
    end_date: String,
    tokens: Vec<GammaToken>,
}

#[derive(Debug, Deserialize)]
struct GammaToken {
    #[serde(rename = "token_id")]
    token_id: String,
    outcome: String,
}

#[derive(Debug, Deserialize)]
struct ClobBook {
    bids: Vec<ClobLevel>,
    asks: Vec<ClobLevel>,
}

#[derive(Debug, Deserialize)]
struct ClobLevel {
    price: f64,
    size: f64,
}
