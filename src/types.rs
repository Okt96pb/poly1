use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Market {
    pub slug: String,
    pub question: String,
    pub yes_token_id: String,
    pub no_token_id: String,
    pub end_time: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct BookSide {
    pub price: f64,
    pub size: f64,
}

#[derive(Debug, Clone)]
pub struct OrderBook {
    pub token_id: String,
    pub best_bid: Option<BookSide>,
    pub best_ask: Option<BookSide>,
    pub ts: DateTime<Utc>,
}

impl OrderBook {
    pub fn mid(&self) -> Option<f64> {
        match (&self.best_bid, &self.best_ask) {
            (Some(bid), Some(ask)) => Some((bid.price + ask.price) * 0.5),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Yes,
    No,
}

#[derive(Debug, Clone)]
pub struct Fill {
    pub side: Side,
    pub token_id: String,
    pub size: f64,
    pub price: f64,
    pub ts: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct Position {
    pub yes_qty: f64,
    pub no_qty: f64,
    pub yes_cost: f64,
    pub no_cost: f64,
}

impl Position {
    pub fn apply_fill(&mut self, fill: &Fill) {
        match fill.side {
            Side::Yes => {
                self.yes_qty += fill.size;
                self.yes_cost += fill.size * fill.price;
            }
            Side::No => {
                self.no_qty += fill.size;
                self.no_cost += fill.size * fill.price;
            }
        }
    }

    pub fn matched_qty(&self) -> f64 {
        self.yes_qty.min(self.no_qty)
    }

    pub fn hedge_cost_per_share(&self) -> Option<f64> {
        let q = self.matched_qty();
        if q <= 0.0 {
            return None;
        }
        Some((self.yes_cost / self.yes_qty.max(1e-9)) + (self.no_cost / self.no_qty.max(1e-9)))
    }

    pub fn guaranteed_pnl(&self) -> f64 {
        let q = self.matched_qty();
        if q <= 0.0 {
            return 0.0;
        }

        let avg_yes = self.yes_cost / self.yes_qty.max(1e-9);
        let avg_no = self.no_cost / self.no_qty.max(1e-9);
        q * (1.0 - avg_yes - avg_no)
    }
}
