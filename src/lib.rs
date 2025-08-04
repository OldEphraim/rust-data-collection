pub mod data;
pub mod indicators;
pub mod backtesting;
pub mod strategies;

// Re-export commonly used types
pub use data::types::{Candle, MarketData, TechnicalIndicators, Signal, TradingSignal, Portfolio, Position, Interval};
pub use data::collector::DataCollector;
pub use indicators::technical::TechnicalAnalysis;
pub use backtesting::engine::{BacktestEngine, BacktestResult};
pub use strategies::simple::{BuyAndHold, MovingAverageCrossover};

// Common error type for the entire crate
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

// Common configuration
#[derive(Debug, Clone)]
pub struct Config {
    pub binance_base_url: String,
    pub data_dir: String,
    pub default_interval: Interval,
    pub max_candles_per_request: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            binance_base_url: "https://api.binance.us".to_string(),
            data_dir: "data".to_string(),
            default_interval: Interval::OneHour,
            max_candles_per_request: 1000,
        }
    }
}

// Utility functions
pub mod utils {
    use chrono::{DateTime, Utc};
    
    /// Convert timestamp from milliseconds to DateTime<Utc>
    pub fn timestamp_to_datetime(timestamp_ms: i64) -> DateTime<Utc> {
        DateTime::from_timestamp_millis(timestamp_ms).unwrap_or_else(|| Utc::now())
    }
    
    /// Convert DateTime<Utc> to timestamp in milliseconds
    pub fn datetime_to_timestamp(dt: DateTime<Utc>) -> i64 {
        dt.timestamp_millis()
    }
    
    /// Calculate percentage change between two values
    pub fn percentage_change(old_value: f64, new_value: f64) -> f64 {
        if old_value == 0.0 {
            0.0
        } else {
            (new_value - old_value) / old_value * 100.0
        }
    }
    
    /// Calculate simple moving average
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
    
    #[cfg(test)]
    mod tests {
        use super::*;
        
        #[test]
        fn test_percentage_change() {
            assert_eq!(percentage_change(100.0, 110.0), 10.0);
            assert_eq!(percentage_change(100.0, 90.0), -10.0);
            assert_eq!(percentage_change(0.0, 100.0), 0.0);
        }
        
        #[test]
        fn test_sma() {
            let values = vec![1.0, 2.0, 3.0, 4.0, 5.0];
            let sma_3 = sma(&values, 3);
            
            assert_eq!(sma_3.len(), 5);
            assert_eq!(sma_3[0], None);
            assert_eq!(sma_3[1], None);
            assert_eq!(sma_3[2], Some(2.0)); // (1+2+3)/3
            assert_eq!(sma_3[3], Some(3.0)); // (2+3+4)/3
            assert_eq!(sma_3[4], Some(4.0)); // (3+4+5)/3
        }
    }
}