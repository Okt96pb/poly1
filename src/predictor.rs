use crate::models::{Prediction, Quote, Side};

#[derive(Debug)]
pub struct RsiDivergencePredictor {
    period: usize,
    lookback: usize,
    mids: Vec<f64>,
    rsis: Vec<f64>,
}

impl RsiDivergencePredictor {
    pub fn new(period: usize, lookback: usize) -> Self {
        Self {
            period,
            lookback,
            mids: Vec::new(),
            rsis: Vec::new(),
        }
    }

    pub fn update(&mut self, quote: Quote) -> Option<Prediction> {
        let mid_yes = (quote.yes_bid + quote.yes_ask) / 2.0;
        let mid_no = (quote.no_bid + quote.no_ask) / 2.0;
        let composite_mid = (mid_yes - mid_no + 1.0) / 2.0;

        self.mids.push(composite_mid);
        if self.mids.len() < self.period + 1 {
            return None;
        }

        let rsi = compute_rsi(&self.mids, self.period)?;
        self.rsis.push(rsi);

        if self.rsis.len() < self.lookback {
            return None;
        }

        let price_trend = trend_slope(&self.mids, self.lookback)?;
        let rsi_trend = trend_slope(&self.rsis, self.lookback)?;

        divergence_signal(price_trend, rsi_trend)
    }
}

fn divergence_signal(price_trend: f64, rsi_trend: f64) -> Option<Prediction> {
    if price_trend > 0.0 && rsi_trend < 0.0 {
        Some(Prediction {
            favored: Side::Yes,
            confidence: rsi_trend.abs().min(1.0),
        })
    } else if price_trend < 0.0 && rsi_trend > 0.0 {
        Some(Prediction {
            favored: Side::No,
            confidence: rsi_trend.abs().min(1.0),
        })
    } else {
        None
    }
}

fn compute_rsi(prices: &[f64], period: usize) -> Option<f64> {
    if prices.len() < period + 1 {
        return None;
    }

    let mut gains = 0.0;
    let mut losses = 0.0;

    for window in prices[prices.len() - period - 1..].windows(2) {
        let delta = window[1] - window[0];
        if delta >= 0.0 {
            gains += delta;
        } else {
            losses -= delta;
        }
    }

    let avg_gain = gains / period as f64;
    let avg_loss = losses / period as f64;

    if avg_loss == 0.0 {
        return Some(100.0);
    }

    let rs = avg_gain / avg_loss;
    Some(100.0 - (100.0 / (1.0 + rs)))
}

fn trend_slope(values: &[f64], lookback: usize) -> Option<f64> {
    if values.len() < lookback {
        return None;
    }

    let slice = &values[values.len() - lookback..];
    let first = slice.first()?;
    let last = slice.last()?;
    Some(last - first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_rsi_all_gains_is_100() {
        let prices: Vec<f64> = (1..=15).map(|v| v as f64).collect();
        let rsi = compute_rsi(&prices, 14).expect("rsi");
        assert!((rsi - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn compute_rsi_with_losses_is_between_bounds() {
        let prices = vec![
            1.0, 1.2, 1.1, 1.3, 1.25, 1.4, 1.35, 1.5, 1.45, 1.6, 1.55, 1.7, 1.65, 1.8, 1.75,
        ];
        let rsi = compute_rsi(&prices, 14).expect("rsi");
        assert!(rsi > 0.0 && rsi < 100.0);
    }

    #[test]
    fn divergence_signal_bullish_when_price_up_rsi_down() {
        let signal = divergence_signal(0.02, -0.05).expect("signal");
        assert!(matches!(signal.favored, Side::Yes));
    }

    #[test]
    fn divergence_signal_bearish_when_price_down_rsi_up() {
        let signal = divergence_signal(-0.02, 0.05).expect("signal");
        assert!(matches!(signal.favored, Side::No));
    }

    #[test]
    fn divergence_signal_none_when_same_direction() {
        let signal = divergence_signal(0.02, 0.05);
        assert!(signal.is_none());
    }
}
