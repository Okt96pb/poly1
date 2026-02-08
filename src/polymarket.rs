use crate::models::{Market, OrderRequest, Quote, Side};
use anyhow::{Context, Result};
use reqwest::Client;
use serde::Deserialize;

#[derive(Debug)]
pub struct PolymarketClient {
    gamma_api_url: String,
    clob_api_url: String,
    http: Client,
}

impl PolymarketClient {
    pub fn new(gamma_api_url: String, clob_api_url: String) -> Self {
        Self {
            gamma_api_url,
            clob_api_url,
            http: Client::new(),
        }
    }

    pub async fn find_market(&self, query: &str) -> Result<Market> {
        let url = format!(
            "{}/markets?limit=50&search={}",
            self.gamma_api_url,
            urlencoding::encode(query)
        );
        let response = self
            .http
            .get(url)
            .send()
            .await
            .context("failed to query gamma markets")?
            .error_for_status()
            .context("gamma markets request returned error")?;

        let markets: Vec<GammaMarket> = response.json().await.context("parse markets")?;
        let market = markets
            .into_iter()
            .find(|market| market.active && market.question.contains(query))
            .context("no active market matched query")?;

        Ok(Market {
            market_id: market.market_id,
            yes_token_id: market.yes_token_id,
            no_token_id: market.no_token_id,
            question: market.question,
            active: market.active,
            slug: market.slug,
        })
    }

    pub async fn find_market_by_slug(&self, slug: &str) -> Result<Market> {
        let url = format!(
            "{}/markets?limit=1&slug={}",
            self.gamma_api_url,
            urlencoding::encode(slug)
        );
        let response = self
            .http
            .get(url)
            .send()
            .await
            .context("failed to query gamma markets by slug")?
            .error_for_status()
            .context("gamma slug request returned error")?;

        let mut markets: Vec<GammaMarket> = response.json().await.context("parse slug markets")?;
        let market = markets.pop().context("no market matched slug")?;

        Ok(Market {
            market_id: market.market_id,
            yes_token_id: market.yes_token_id,
            no_token_id: market.no_token_id,
            question: market.question,
            active: market.active,
            slug: market.slug,
        })
    }

    pub async fn get_quote(&self, yes_token_id: &str, no_token_id: &str) -> Result<Quote> {
        let yes_book = self.fetch_orderbook(yes_token_id).await?;
        let no_book = self.fetch_orderbook(no_token_id).await?;

        Ok(Quote {
            yes_bid: yes_book.best_bid,
            yes_ask: yes_book.best_ask,
            no_bid: no_book.best_bid,
            no_ask: no_book.best_ask,
        })
    }

    pub async fn place_order(&self, order: OrderRequest) -> Result<()> {
        println!("Place order: {:?}", order);
        Ok(())
    }

    async fn fetch_orderbook(&self, token_id: &str) -> Result<OrderbookSummary> {
        let url = format!("{}/orderbook/{}", self.clob_api_url, token_id);
        let response = self
            .http
            .get(url)
            .send()
            .await
            .context("failed to query orderbook")?
            .error_for_status()
            .context("orderbook request returned error")?;
        let book: OrderbookSummary = response.json().await.context("parse orderbook")?;
        Ok(book)
    }
}

#[derive(Debug, Deserialize)]
struct GammaMarket {
    #[serde(rename = "id")]
    market_id: String,
    question: String,
    active: bool,
    slug: String,
    #[serde(rename = "yesTokenId")]
    yes_token_id: String,
    #[serde(rename = "noTokenId")]
    no_token_id: String,
}

#[derive(Debug, Deserialize)]
struct OrderbookSummary {
    #[serde(rename = "best_bid")]
    best_bid: f64,
    #[serde(rename = "best_ask")]
    best_ask: f64,
}

#[allow(dead_code)]
pub fn hedge_side(favored: Side) -> Side {
    match favored {
        Side::Yes => Side::No,
        Side::No => Side::Yes,
    }
}
