use crate::config::Config;
use crate::models::{OrderRequest, Prediction, Quote, Side};

#[derive(Debug)]
pub struct Strategy {
    config: Config,
}

impl Strategy {
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    pub fn directional_order(&self, quote: Quote, prediction: Prediction) -> OrderRequest {
        let price = match prediction.favored {
            Side::Yes => quote.yes_ask,
            Side::No => quote.no_ask,
        };

        OrderRequest {
            side: prediction.favored,
            price,
            shares: self.config.order_size_shares,
        }
    }

    pub fn hedge_order(&self, quote: Quote, side: Side) -> OrderRequest {
        let price = match side {
            Side::Yes => quote.yes_ask,
            Side::No => quote.no_ask,
        };

        OrderRequest {
            side,
            price,
            shares: self.config.order_size_shares,
        }
    }
}
