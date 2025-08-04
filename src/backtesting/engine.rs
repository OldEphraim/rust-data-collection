use crate::data::types::{Candle, Portfolio, Position, TradingSignal, Signal};
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Backtesting engine for evaluating trading strategies
pub struct BacktestEngine {
    initial_capital: f64,
    commission_rate: f64,  // Trading commission as percentage (e.g., 0.1 for 0.1%)
}

impl BacktestEngine {
    pub fn new(initial_capital: f64, commission_rate: f64) -> Self {
        Self {
            initial_capital,
            commission_rate,
        }
    }

    /// Run a backtest with the given signals and price data
    pub fn run_backtest(
        &self,
        candles: &[Candle],
        signals: &[TradingSignal],
    ) -> Result<BacktestResult> {
        let mut portfolio = Portfolio::new(self.initial_capital);
        let mut trades = Vec::new();
        let mut equity_curve = Vec::new();
        
        // Track portfolio value over time
        let mut max_portfolio_value = self.initial_capital;
        let mut max_drawdown = 0.0;

        let mut executed_signals = std::collections::HashSet::new();

        // Process each candle
        for candle in candles {
            // Update position prices
            for position in &mut portfolio.positions {
                if position.symbol == candle.symbol {
                    position.update_price(candle.close);
                }
            }
            portfolio.update_total_value();

            // Check for trading signals at this timestamp (with some tolerance)
            if let Some((signal_idx, signal)) = signals.iter().enumerate().find(|(idx, s)| {
                let time_diff = (s.timestamp - candle.timestamp).num_seconds().abs();
                time_diff <= 3600 && !executed_signals.contains(idx) // Within 1 hour and not already executed
            }) {
                self.execute_signal(&mut portfolio, signal, &mut trades)?;
                executed_signals.insert(signal_idx);
            }

            // Update max portfolio value and calculate drawdown
            if portfolio.total_value > max_portfolio_value {
                max_portfolio_value = portfolio.total_value;
            }
            
            let current_drawdown = (max_portfolio_value - portfolio.total_value) / max_portfolio_value;
            if current_drawdown > max_drawdown {
                max_drawdown = current_drawdown;
            }

            // Record equity point
            equity_curve.push(EquityPoint {
                timestamp: candle.timestamp,
                portfolio_value: portfolio.total_value,
                cash: portfolio.cash,
                positions_value: portfolio.positions.iter().map(|p| p.market_value()).sum(),
            });
        }

        // Calculate final metrics
        let total_return = (portfolio.total_value - self.initial_capital) / self.initial_capital;
        let total_trades = trades.len();
        let winning_trades = trades.iter().filter(|t| t.pnl > 0.0).count();
        let win_rate = if total_trades > 0 { 
            winning_trades as f64 / total_trades as f64 
        } else { 
            0.0 
        };

        let sharpe_ratio = self.calculate_sharpe_ratio(&equity_curve);

        Ok(BacktestResult {
            initial_capital: self.initial_capital,
            final_portfolio_value: portfolio.total_value,
            total_return,
            max_drawdown,
            sharpe_ratio,
            total_trades,
            winning_trades,
            win_rate,
            trades,
            equity_curve,
            final_portfolio: portfolio,
        })
    }

    /// Execute a trading signal
    fn execute_signal(
        &self,
        portfolio: &mut Portfolio,
        signal: &TradingSignal,
        trades: &mut Vec<Trade>,
    ) -> Result<()> {
        match signal.signal {
            Signal::Buy => {
                // Use all available cash to buy
                let trade_amount = portfolio.cash * 0.95; // Leave 5% cash buffer
                if trade_amount > 10.0 { // Minimum trade size
                    let commission = trade_amount * self.commission_rate / 100.0;
                    let net_amount = trade_amount - commission;
                    let quantity = net_amount / signal.price;

                    // Check if we already have a position in this symbol
                    if let Some(position) = portfolio.positions.iter_mut()
                        .find(|p| p.symbol == "BTCUSDT") // Look for BTCUSDT position
                    {
                        // Add to existing position
                        let new_total_cost = position.quantity * position.avg_price + net_amount;
                        let new_total_quantity = position.quantity + quantity;
                        position.avg_price = new_total_cost / new_total_quantity;
                        position.quantity = new_total_quantity;
                    } else {
                        // Create new position
                        let symbol = "BTCUSDT".to_string();
                        let position = Position::new(symbol.clone(), quantity, signal.price);
                        portfolio.positions.push(position);
                    }

                    portfolio.cash -= trade_amount;

                    trades.push(Trade {
                        timestamp: signal.timestamp,
                        signal_type: Signal::Buy,
                        symbol: "BTCUSDT".to_string(),
                        quantity,
                        price: signal.price,
                        commission,
                        pnl: 0.0, // Will be calculated when position is closed
                    });
                }
            }
            Signal::Sell => {
                // Sell all positions
                let positions_to_sell: Vec<_> = portfolio.positions.clone();
                for position in positions_to_sell {
                    let trade_value = position.quantity * signal.price;
                    let commission = trade_value * self.commission_rate / 100.0;
                    let net_proceeds = trade_value - commission;
                    
                    portfolio.cash += net_proceeds;
                    
                    let pnl = net_proceeds - (position.quantity * position.avg_price);

                    trades.push(Trade {
                        timestamp: signal.timestamp,
                        signal_type: Signal::Sell,
                        symbol: position.symbol.clone(),
                        quantity: position.quantity,
                        price: signal.price,
                        commission,
                        pnl,
                    });
                }
                
                // Clear all positions
                portfolio.positions.clear();
            }
            Signal::Hold => {
                // Do nothing
            }
        }

        Ok(())
    }

    /// Calculate Sharpe ratio from equity curve
    fn calculate_sharpe_ratio(&self, equity_curve: &[EquityPoint]) -> f64 {
        if equity_curve.len() < 2 {
            return 0.0;
        }

        // Calculate daily returns
        let mut returns = Vec::new();
        for i in 1..equity_curve.len() {
            let prev_value = equity_curve[i - 1].portfolio_value;
            let curr_value = equity_curve[i].portfolio_value;
            if prev_value > 0.0 {
                let daily_return = (curr_value - prev_value) / prev_value;
                returns.push(daily_return);
            }
        }

        if returns.is_empty() {
            return 0.0;
        }

        // Calculate mean and standard deviation of returns
        let mean_return: f64 = returns.iter().sum::<f64>() / returns.len() as f64;
        let variance: f64 = returns.iter()
            .map(|r| (r - mean_return).powi(2))
            .sum::<f64>() / returns.len() as f64;
        let std_dev = variance.sqrt();

        if std_dev == 0.0 {
            0.0
        } else {
            // Annualized Sharpe ratio (assuming hourly data, risk-free rate = 0)
            mean_return / std_dev * (8760.0_f64).sqrt() // 8760 hours in a year
        }
    }
}

impl Default for BacktestEngine {
    fn default() -> Self {
        Self::new(10000.0, 0.1) // $10k initial capital, 0.1% commission
    }
}

/// Results of a backtest
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestResult {
    pub initial_capital: f64,
    pub final_portfolio_value: f64,
    pub total_return: f64,
    pub max_drawdown: f64,
    pub sharpe_ratio: f64,
    pub total_trades: usize,
    pub winning_trades: usize,
    pub win_rate: f64,
    pub trades: Vec<Trade>,
    pub equity_curve: Vec<EquityPoint>,
    pub final_portfolio: Portfolio,
}

impl BacktestResult {
    /// Print a summary of the backtest results
    pub fn print_summary(&self) {
        println!("📊 Backtest Results Summary");
        println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
        println!("💰 Initial Capital:    ${:>12.2}", self.initial_capital);
        println!("💰 Final Value:        ${:>12.2}", self.final_portfolio_value);
        println!("📈 Total Return:       {:>12.2}%", self.total_return * 100.0);
        println!("📉 Max Drawdown:       {:>12.2}%", self.max_drawdown * 100.0);
        println!("📊 Sharpe Ratio:       {:>12.2}", self.sharpe_ratio);
        println!("🔄 Total Trades:       {:>12}", self.total_trades);
        println!("✅ Winning Trades:     {:>12}", self.winning_trades);
        println!("🎯 Win Rate:           {:>12.2}%", self.win_rate * 100.0);
        println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
        
        if self.total_return > 0.0 {
            println!("🎉 Strategy was profitable!");
        } else {
            println!("📉 Strategy lost money.");
        }
    }
}

/// A single trade execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trade {
    pub timestamp: DateTime<Utc>,
    pub signal_type: Signal,
    pub symbol: String,
    pub quantity: f64,
    pub price: f64,
    pub commission: f64,
    pub pnl: f64,
}

/// Portfolio value at a point in time
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquityPoint {
    pub timestamp: DateTime<Utc>,
    pub portfolio_value: f64,
    pub cash: f64,
    pub positions_value: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::types::Candle;
    use chrono::Utc;

    #[test]
    fn test_backtest_engine_creation() {
        let engine = BacktestEngine::new(10000.0, 0.1);
        assert_eq!(engine.initial_capital, 10000.0);
        assert_eq!(engine.commission_rate, 0.1);
    }

    #[test]
    fn test_simple_backtest() {
        let engine = BacktestEngine::default();
        
        // Create simple test data
        let candles = vec![
            Candle::new(
                chrono::Utc::now(),
                100.0, 110.0, 95.0, 105.0, 1000.0,
                "BTCUSDT".to_string(),
            ),
            Candle::new(
                chrono::Utc::now() + chrono::Duration::hours(1),
                105.0, 115.0, 100.0, 110.0, 1200.0,
                "BTCUSDT".to_string(),
            ),
        ];

        // Create simple signals - buy at first candle
        let signals = vec![
            TradingSignal {
                timestamp: chrono::Utc::now(),
                signal: Signal::Buy,
                confidence: 0.8,
                price: 105.0,
                reason: "Test buy signal".to_string(),
            },
        ];

        let result = engine.run_backtest(&candles, &signals).unwrap();
        
        // Debug output
        println!("Initial capital: {}", result.initial_capital);
        println!("Final portfolio value: {}", result.final_portfolio_value);
        println!("Total trades: {}", result.total_trades);
        println!("Final cash: {}", result.final_portfolio.cash);
        println!("Positions: {:?}", result.final_portfolio.positions);
        
        // Should have executed the buy trade (might be 1 or 2 due to timestamp matching)
        assert!(result.total_trades >= 1, "Should have executed at least one trade");
        
        // Portfolio should have less cash (spent on buying)
        assert!(result.final_portfolio.cash < result.initial_capital, 
                "Should have spent cash on buying. Cash: {}, Initial: {}", 
                result.final_portfolio.cash, result.initial_capital);
        
        // Should have at least one position
        assert!(result.final_portfolio.positions.len() > 0, "Should have created a position");
        
        // Portfolio should be profitable (price went from 105 to 110)
        assert!(result.final_portfolio_value > result.initial_capital,
                "Should be profitable. Final: {}, Initial: {}", 
                result.final_portfolio_value, result.initial_capital);
    }

    #[test]
    fn test_sharpe_ratio_calculation() {
        let engine = BacktestEngine::default();
        
        // Create equity curve with positive returns
        let equity_curve = vec![
            EquityPoint {
                timestamp: Utc::now(),
                portfolio_value: 10000.0,
                cash: 5000.0,
                positions_value: 5000.0,
            },
            EquityPoint {
                timestamp: Utc::now() + chrono::Duration::hours(1),
                portfolio_value: 10100.0,
                cash: 5000.0,
                positions_value: 5100.0,
            },
            EquityPoint {
                timestamp: Utc::now() + chrono::Duration::hours(2),
                portfolio_value: 10200.0,
                cash: 5000.0,
                positions_value: 5200.0,
            },
        ];

        let sharpe = engine.calculate_sharpe_ratio(&equity_curve);
        assert!(sharpe > 0.0); // Should be positive for upward trending equity
    }
}