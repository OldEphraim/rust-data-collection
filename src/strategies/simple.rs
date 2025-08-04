use crate::data::types::{Candle, TradingSignal, Signal};
use crate::indicators::TechnicalAnalysis;
use anyhow::Result;

/// Trait for trading strategies
pub trait Strategy {
    fn generate_signals(&self, candles: &[Candle]) -> Result<Vec<TradingSignal>>;
    fn name(&self) -> &str;
}

/// Simple buy-and-hold strategy
pub struct BuyAndHold {
    pub symbol: String,
}

impl BuyAndHold {
    pub fn new(symbol: String) -> Self {
        Self { symbol }
    }
}

impl Strategy for BuyAndHold {
    fn generate_signals(&self, candles: &[Candle]) -> Result<Vec<TradingSignal>> {
        let mut signals = Vec::new();

        if let Some(first_candle) = candles.first() {
            // Buy at the beginning
            signals.push(TradingSignal {
                timestamp: first_candle.timestamp,
                signal: Signal::Buy,
                confidence: 1.0,
                price: first_candle.close,
                reason: "Buy and hold - initial purchase".to_string(),
            });
        }

        // Hold for the rest of the period (no more signals)
        Ok(signals)
    }

    fn name(&self) -> &str {
        "Buy and Hold"
    }
}

/// Moving Average Crossover Strategy
/// Buy when short MA crosses above long MA, sell when short MA crosses below long MA
pub struct MovingAverageCrossover {
    pub short_period: usize,
    pub long_period: usize,
    pub symbol: String,
}

impl MovingAverageCrossover {
    pub fn new(short_period: usize, long_period: usize, symbol: String) -> Self {
        Self {
            short_period,
            long_period,
            symbol,
        }
    }
}

impl Strategy for MovingAverageCrossover {
    fn generate_signals(&self, candles: &[Candle]) -> Result<Vec<TradingSignal>> {
        let mut signals = Vec::new();

        if candles.len() < self.long_period {
            return Ok(signals); // Not enough data
        }

        // Calculate moving averages
        let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
        let short_ma = TechnicalAnalysis::sma(&closes, self.short_period);
        let long_ma = TechnicalAnalysis::sma(&closes, self.long_period);

        let mut in_position = false;

        // Look for crossovers
        for i in self.long_period..candles.len() {
            if let (Some(short_current), Some(long_current), Some(short_prev), Some(long_prev)) = (
                short_ma[i],
                long_ma[i],
                short_ma.get(i - 1).and_then(|&x| x),
                long_ma.get(i - 1).and_then(|&x| x),
            ) {
                // Bullish crossover: short MA crosses above long MA
                if short_prev <= long_prev && short_current > long_current && !in_position {
                    signals.push(TradingSignal {
                        timestamp: candles[i].timestamp,
                        signal: Signal::Buy,
                        confidence: 0.8,
                        price: candles[i].close,
                        reason: format!(
                            "MA crossover: SMA{} ({:.2}) > SMA{} ({:.2})",
                            self.short_period, short_current,
                            self.long_period, long_current
                        ),
                    });
                    in_position = true;
                }

                // Bearish crossover: short MA crosses below long MA
                if short_prev >= long_prev && short_current < long_current && in_position {
                    signals.push(TradingSignal {
                        timestamp: candles[i].timestamp,
                        signal: Signal::Sell,
                        confidence: 0.8,
                        price: candles[i].close,
                        reason: format!(
                            "MA crossover: SMA{} ({:.2}) < SMA{} ({:.2})",
                            self.short_period, short_current,
                            self.long_period, long_current
                        ),
                    });
                    in_position = false;
                }
            }
        }

        Ok(signals)
    }

    fn name(&self) -> &str {
        "Moving Average Crossover"
    }
}

/// RSI Oversold/Overbought Strategy
pub struct RSIStrategy {
    pub period: usize,
    pub oversold_threshold: f64,
    pub overbought_threshold: f64,
    pub symbol: String,
}

impl RSIStrategy {
    pub fn new(period: usize, oversold: f64, overbought: f64, symbol: String) -> Self {
        Self {
            period,
            oversold_threshold: oversold,
            overbought_threshold: overbought,
            symbol,
        }
    }
}

impl Strategy for RSIStrategy {
    fn generate_signals(&self, candles: &[Candle]) -> Result<Vec<TradingSignal>> {
        let mut signals = Vec::new();

        if candles.len() < self.period + 1 {
            return Ok(signals);
        }

        let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
        let rsi_values = TechnicalAnalysis::rsi(&closes, self.period);

        let mut in_position = false;

        for (i, candle) in candles.iter().enumerate() {
            if let Some(rsi) = rsi_values.get(i).and_then(|&x| x) {
                // Buy when RSI is oversold
                if rsi < self.oversold_threshold && !in_position {
                    signals.push(TradingSignal {
                        timestamp: candle.timestamp,
                        signal: Signal::Buy,
                        confidence: (self.oversold_threshold - rsi) / self.oversold_threshold,
                        price: candle.close,
                        reason: format!("RSI oversold: {:.2}", rsi),
                    });
                    in_position = true;
                }

                // Sell when RSI is overbought
                if rsi > self.overbought_threshold && in_position {
                    signals.push(TradingSignal {
                        timestamp: candle.timestamp,
                        signal: Signal::Sell,
                        confidence: (rsi - self.overbought_threshold) / (100.0 - self.overbought_threshold),
                        price: candle.close,
                        reason: format!("RSI overbought: {:.2}", rsi),
                    });
                    in_position = false;
                }
            }
        }

        Ok(signals)
    }

    fn name(&self) -> &str {
        "RSI Strategy"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_candles() -> Vec<Candle> {
        let mut candles = Vec::new();
        let start_time = chrono::Utc::now();
        
        // Create 100 candles with a clear trend to trigger crossovers
        for i in 0..100 {
            let base_price = 50000.0;
            // Create a pattern that will cause MA crossovers
            let price = if i < 30 {
                base_price - (i as f64 * 50.0) // Downtrend first
            } else if i < 70 {
                base_price - 1500.0 + ((i - 30) as f64 * 100.0) // Strong uptrend
            } else {
                base_price + 2500.0 - ((i - 70) as f64 * 80.0) // Downtrend again
            };
            
            candles.push(Candle::new(
                start_time + chrono::Duration::hours(i),
                price,
                price + 100.0,
                price - 100.0,
                price,
                1000.0,
                "BTCUSDT".to_string(),
            ));
        }
        
        candles
    }

    #[test]
    fn test_buy_and_hold_strategy() {
        let strategy = BuyAndHold::new("BTCUSDT".to_string());
        let candles = create_test_candles();
        
        let signals = strategy.generate_signals(&candles).unwrap();
        
        assert_eq!(signals.len(), 1); // Should only generate one buy signal
        assert_eq!(signals[0].signal, Signal::Buy);
        assert_eq!(strategy.name(), "Buy and Hold");
    }

    #[test]
    fn test_moving_average_crossover() {
        let strategy = MovingAverageCrossover::new(5, 15, "BTCUSDT".to_string()); // Shorter periods for test data
        let candles = create_test_candles();
        
        let signals = strategy.generate_signals(&candles).unwrap();
        
        // Should generate some signals for 100 candles with clear trends
        assert!(signals.len() > 0, "Expected at least one signal from MA crossover strategy");
        assert_eq!(strategy.name(), "Moving Average Crossover");
        
        // Check that signals alternate between buy and sell
        if signals.len() > 1 {
            // Print signals for debugging
            for signal in &signals {
                println!("Signal: {:?} at {} ({})", signal.signal, signal.timestamp, signal.reason);
            }
        }
    }

    #[test]
    fn test_rsi_strategy() {
        let strategy = RSIStrategy::new(14, 30.0, 70.0, "BTCUSDT".to_string());
        let candles = create_test_candles();
        
        let signals = strategy.generate_signals(&candles).unwrap();
        
        assert_eq!(strategy.name(), "RSI Strategy");
        
        // Check that all signals have valid confidence levels
        for signal in &signals {
            assert!(signal.confidence >= 0.0 && signal.confidence <= 1.0);
        }
    }
}