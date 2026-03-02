use std::collections::VecDeque;

use chrono::{DateTime, Utc};

#[derive(Debug, Clone)]
struct Tick {
    ts: DateTime<Utc>,
    yes_mid: f64,
    no_mid: f64,
    yes_imbalance: f64,
    no_imbalance: f64,
}

#[derive(Debug, Clone)]
pub struct Predictor {
    history: VecDeque<Tick>,
    max_len: usize,
}

#[derive(Debug, Clone)]
pub struct Prediction {
    pub prob_yes_up_10s: f64,
    pub prob_no_up_10s: f64,
    pub confidence: f64,
}

impl Predictor {
    pub fn new(max_len: usize) -> Self {
        Self {
            history: VecDeque::new(),
            max_len,
        }
    }

    pub fn observe(
        &mut self,
        ts: DateTime<Utc>,
        yes_mid: f64,
        no_mid: f64,
        yes_imbalance: f64,
        no_imbalance: f64,
    ) {
        self.history.push_back(Tick {
            ts,
            yes_mid,
            no_mid,
            yes_imbalance,
            no_imbalance,
        });

        while self.history.len() > self.max_len {
            let _ = self.history.pop_front();
        }
    }

    pub fn predict(&self, horizon_sec: i64) -> Option<Prediction> {
        if self.history.len() < 4 {
            return None;
        }

        let now = self.history.back()?;
        let baseline = self
            .history
            .iter()
            .rev()
            .find(|x| (now.ts - x.ts).num_seconds() >= horizon_sec / 2)?;

        let yes_momentum = now.yes_mid - baseline.yes_mid;
        let no_momentum = now.no_mid - baseline.no_mid;
        let spread_pressure = (now.yes_mid + now.no_mid) - 1.0;

        let yes_score = 6.0 * yes_momentum + 1.5 * now.yes_imbalance - 2.0 * spread_pressure;
        let no_score = 6.0 * no_momentum + 1.5 * now.no_imbalance - 2.0 * spread_pressure;

        let prob_yes = sigmoid(yes_score);
        let prob_no = sigmoid(no_score);
        let confidence = (prob_yes - 0.5).abs().max((prob_no - 0.5).abs()) * 2.0;

        Some(Prediction {
            prob_yes_up_10s: prob_yes,
            prob_no_up_10s: prob_no,
            confidence,
        })
    }
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}
