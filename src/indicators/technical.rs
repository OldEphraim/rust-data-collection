use crate::data::types::{Candle, TechnicalIndicators};
use anyhow::Result;

pub struct TechnicalAnalysis;

impl TechnicalAnalysis {
    /// Calculate all technical indicators for a series of candles
    pub fn calculate_all(candles: &[Candle]) -> Result<TechnicalIndicators> {
        let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
        let _highs: Vec<f64> = candles.iter().map(|c| c.high).collect();
        let _lows: Vec<f64> = candles.iter().map(|c| c.low).collect();
        let volumes: Vec<f64> = candles.iter().map(|c| c.volume).collect();

        Ok(TechnicalIndicators {
            sma_20: Self::sma(&closes, 20),
            sma_50: Self::sma(&closes, 50),
            ema_12: Self::ema(&closes, 12),
            ema_26: Self::ema(&closes, 26),
            rsi_14: Self::rsi(&closes, 14),
            macd: Self::macd(&closes),
            macd_signal: Self::macd_signal(&closes),
            macd_histogram: Self::macd_histogram(&closes),
            bb_upper: Self::bollinger_bands_upper(&closes, 20, 2.0),
            bb_middle: Self::sma(&closes, 20),
            bb_lower: Self::bollinger_bands_lower(&closes, 20, 2.0),
            volume_sma: Self::sma(&volumes, 20),
        })
    }

    /// Simple Moving Average
    pub fn sma(values: &[f64], period: usize) -> Vec<Option<f64>> {
        let mut result = Vec::with_capacity(values.len());
        
        for i in 0..values.len() {
            if i + 1 >= period {
                let sum: f64 = values[i + 1 - period..=i].iter().sum();
                result.push(Some(sum / period as f64));
            } else {
                result.push(None);
            }
        }
        
        result
    }

    /// Exponential Moving Average
    pub fn ema(values: &[f64], period: usize) -> Vec<Option<f64>> {
        let mut result = Vec::with_capacity(values.len());
        let multiplier = 2.0 / (period as f64 + 1.0);
        let mut ema = None;

        for (i, &value) in values.iter().enumerate() {
            if i == 0 {
                ema = Some(value);
                result.push(ema);
            } else if let Some(prev_ema) = ema {
                ema = Some((value - prev_ema) * multiplier + prev_ema);
                result.push(ema);
            } else {
                result.push(None);
            }
        }

        result
    }

    /// Relative Strength Index
    pub fn rsi(values: &[f64], period: usize) -> Vec<Option<f64>> {
        let mut result = Vec::with_capacity(values.len());
        
        if values.len() < period + 1 {
            return vec![None; values.len()];
        }

        // Calculate price changes
        let mut gains = Vec::new();
        let mut losses = Vec::new();
        
        for i in 1..values.len() {
            let change = values[i] - values[i - 1];
            if change > 0.0 {
                gains.push(change);
                losses.push(0.0);
            } else {
                gains.push(0.0);
                losses.push(-change);
            }
        }

        // First RSI value uses simple average
        result.push(None); // No RSI for first value
        
        for i in 0..gains.len() {
            if i + 1 >= period {
                let avg_gain: f64 = gains[i + 1 - period..=i].iter().sum::<f64>() / period as f64;
                let avg_loss: f64 = losses[i + 1 - period..=i].iter().sum::<f64>() / period as f64;
                
                if avg_loss == 0.0 {
                    result.push(Some(100.0));
                } else {
                    let rs = avg_gain / avg_loss;
                    let rsi = 100.0 - (100.0 / (1.0 + rs));
                    result.push(Some(rsi));
                }
            } else {
                result.push(None);
            }
        }

        result
    }

    /// MACD Line (12-period EMA - 26-period EMA)
    pub fn macd(values: &[f64]) -> Vec<Option<f64>> {
        let ema_12 = Self::ema(values, 12);
        let ema_26 = Self::ema(values, 26);
        
        ema_12.iter().zip(ema_26.iter()).map(|(e12, e26)| {
            match (e12, e26) {
                (Some(ema12), Some(ema26)) => Some(ema12 - ema26),
                _ => None,
            }
        }).collect()
    }

    /// MACD Signal Line (9-period EMA of MACD)
    pub fn macd_signal(values: &[f64]) -> Vec<Option<f64>> {
        let macd_line = Self::macd(values);
        let macd_values: Vec<f64> = macd_line.iter()
            .filter_map(|&x| x)
            .collect();
        
        if macd_values.is_empty() {
            return vec![None; values.len()];
        }

        let signal_ema = Self::ema(&macd_values, 9);
        
        // Map back to original length
        let mut result = vec![None; values.len()];
        let mut signal_idx = 0;
        
        for (i, macd_val) in macd_line.iter().enumerate() {
            if macd_val.is_some() {
                if signal_idx < signal_ema.len() {
                    result[i] = signal_ema[signal_idx];
                    signal_idx += 1;
                }
            }
        }
        
        result
    }

    /// MACD Histogram (MACD - Signal)
    pub fn macd_histogram(values: &[f64]) -> Vec<Option<f64>> {
        let macd_line = Self::macd(values);
        let signal_line = Self::macd_signal(values);
        
        macd_line.iter().zip(signal_line.iter()).map(|(macd, signal)| {
            match (macd, signal) {
                (Some(m), Some(s)) => Some(m - s),
                _ => None,
            }
        }).collect()
    }

    /// Bollinger Bands Upper Band
    pub fn bollinger_bands_upper(values: &[f64], period: usize, std_dev: f64) -> Vec<Option<f64>> {
        let sma_values = Self::sma(values, period);
        let std_values = Self::rolling_std(values, period);
        
        sma_values.iter().zip(std_values.iter()).map(|(sma, std)| {
            match (sma, std) {
                (Some(s), Some(st)) => Some(s + (std_dev * st)),
                _ => None,
            }
        }).collect()
    }

    /// Bollinger Bands Lower Band
    pub fn bollinger_bands_lower(values: &[f64], period: usize, std_dev: f64) -> Vec<Option<f64>> {
        let sma_values = Self::sma(values, period);
        let std_values = Self::rolling_std(values, period);
        
        sma_values.iter().zip(std_values.iter()).map(|(sma, std)| {
            match (sma, std) {
                (Some(s), Some(st)) => Some(s - (std_dev * st)),
                _ => None,
            }
        }).collect()
    }

    /// Rolling Standard Deviation
    fn rolling_std(values: &[f64], period: usize) -> Vec<Option<f64>> {
        let mut result = Vec::with_capacity(values.len());
        
        for i in 0..values.len() {
            if i + 1 >= period {
                let window = &values[i + 1 - period..=i];
                let mean: f64 = window.iter().sum::<f64>() / period as f64;
                let variance: f64 = window.iter()
                    .map(|&x| (x - mean).powi(2))
                    .sum::<f64>() / period as f64;
                result.push(Some(variance.sqrt()));
            } else {
                result.push(None);
            }
        }
        
        result
    }

    /// Calculate Williams %R
    pub fn williams_r(highs: &[f64], lows: &[f64], closes: &[f64], period: usize) -> Vec<Option<f64>> {
        let mut result = Vec::with_capacity(closes.len());
        
        for i in 0..closes.len() {
            if i + 1 >= period {
                let window_high = highs[i + 1 - period..=i].iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let window_low = lows[i + 1 - period..=i].iter().copied().fold(f64::INFINITY, f64::min);
                let current_close = closes[i];
                
                if window_high != window_low {
                    let williams_r = ((window_high - current_close) / (window_high - window_low)) * -100.0;
                    result.push(Some(williams_r));
                } else {
                    result.push(Some(0.0));
                }
            } else {
                result.push(None);
            }
        }
        
        result
    }

    /// Calculate Stochastic Oscillator %K
    pub fn stochastic_k(highs: &[f64], lows: &[f64], closes: &[f64], period: usize) -> Vec<Option<f64>> {
        let mut result = Vec::with_capacity(closes.len());
        
        for i in 0..closes.len() {
            if i + 1 >= period {
                let window_high = highs[i + 1 - period..=i].iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let window_low = lows[i + 1 - period..=i].iter().copied().fold(f64::INFINITY, f64::min);
                let current_close = closes[i];
                
                if window_high != window_low {
                    let k = ((current_close - window_low) / (window_high - window_low)) * 100.0;
                    result.push(Some(k));
                } else {
                    result.push(Some(50.0));
                }
            } else {
                result.push(None);
            }
        }
        
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_sma() {
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let sma_3 = TechnicalAnalysis::sma(&values, 3);
        
        assert_eq!(sma_3.len(), 5);
        assert_eq!(sma_3[0], None);
        assert_eq!(sma_3[1], None);
        assert_relative_eq!(sma_3[2].unwrap(), 2.0, epsilon = 1e-10);
        assert_relative_eq!(sma_3[3].unwrap(), 3.0, epsilon = 1e-10);
        assert_relative_eq!(sma_3[4].unwrap(), 4.0, epsilon = 1e-10);
    }

    #[test]
    fn test_ema() {
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let ema_3 = TechnicalAnalysis::ema(&values, 3);
        
        assert_eq!(ema_3.len(), 5);
        assert!(ema_3[0].is_some());
        assert!(ema_3[4].unwrap() > 4.0); // EMA should be closer to recent values
    }

    #[test]
    fn test_rsi() {
        // Create a price series that goes up then down
        let values = vec![10.0, 11.0, 12.0, 13.0, 14.0, 13.0, 12.0, 11.0, 10.0, 9.0];
        let rsi = TechnicalAnalysis::rsi(&values, 5);
        
        // RSI should be between 0 and 100
        for rsi_val in rsi.iter().flatten() {
            assert!(*rsi_val >= 0.0 && *rsi_val <= 100.0);
        }
    }

    #[test]
    fn test_macd() {
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 
                         11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0, 20.0,
                         21.0, 22.0, 23.0, 24.0, 25.0, 26.0, 27.0, 28.0, 29.0, 30.0];
        let macd = TechnicalAnalysis::macd(&values);
        
        assert_eq!(macd.len(), values.len());
        // For an uptrending series, MACD should generally be positive
        let last_macd = macd.last().unwrap();
        assert!(last_macd.is_some());
    }

    #[test]
    fn test_bollinger_bands() {
        let values = vec![20.0, 21.0, 22.0, 23.0, 24.0, 25.0, 24.0, 23.0, 22.0, 21.0,
                         20.0, 21.0, 22.0, 23.0, 24.0, 25.0, 26.0, 27.0, 28.0, 29.0];
        
        let bb_upper = TechnicalAnalysis::bollinger_bands_upper(&values, 10, 2.0);
        let bb_lower = TechnicalAnalysis::bollinger_bands_lower(&values, 10, 2.0);
        let bb_middle = TechnicalAnalysis::sma(&values, 10);
        
        // Upper band should be above middle, middle above lower
        for i in 10..values.len() {
            if let (Some(upper), Some(middle), Some(lower)) = (bb_upper[i], bb_middle[i], bb_lower[i]) {
                assert!(upper > middle);
                assert!(middle > lower);
            }
        }
    }
}