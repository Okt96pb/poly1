use crate::{config::Config, types::Position};

#[derive(Debug, Clone)]
pub struct RiskManager {
    cfg: Config,
}

impl RiskManager {
    pub fn new(cfg: Config) -> Self {
        Self { cfg }
    }

    pub fn can_add(&self, pos: &Position, qty: f64) -> bool {
        let total = pos.yes_qty + pos.no_qty;
        if total + qty > self.cfg.max_total_shares {
            return false;
        }

        let unhedged = (pos.yes_qty - pos.no_qty).abs();
        if unhedged + qty > self.cfg.max_unhedged_shares {
            return false;
        }

        true
    }

    pub fn should_force_hedge(&self, pos: &Position) -> bool {
        (pos.yes_qty - pos.no_qty).abs() >= self.cfg.max_unhedged_shares * 0.8
    }
}
