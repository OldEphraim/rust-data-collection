use ai_trading_system::{
    DataCollector, BacktestEngine, 
    BuyAndHold, MovingAverageCrossover,
};
use ai_trading_system::strategies::simple::{Strategy, RSIStrategy};
use anyhow::Result;
use tracing::{info, error};
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter("ai_trading_system=info,backtester=info")
        .init();

    info!("🎯 Starting Strategy Backtesting");

    // Try to load existing data first
    let candles = match load_existing_data().await {
        Ok(data) => {
            info!("📊 Loaded {} candles from existing data", data.len());
            data
        }
        Err(_) => {
            info!("📥 No existing data found, collecting fresh data...");
            collect_sample_data().await?
        }
    };

    if candles.is_empty() {
        error!("❌ No data available for backtesting");
        return Ok(());
    }

    // Filter to just Bitcoin for initial testing
    let btc_candles: Vec<_> = candles.iter()
        .filter(|c| c.symbol == "BTCUSDT")
        .cloned()
        .collect();

    if btc_candles.is_empty() {
        error!("❌ No Bitcoin data found");
        return Ok(());
    }

    info!("🪙 Using {} Bitcoin candles for backtesting", btc_candles.len());
    info!("📅 Date range: {} to {}", 
          btc_candles.first().unwrap().timestamp,
          btc_candles.last().unwrap().timestamp);

    // Initialize backtesting engine
    let engine = BacktestEngine::new(10000.0, 0.1); // $10k capital, 0.1% commission

    // Test different strategies
    let strategies: Vec<Box<dyn Strategy>> = vec![
        Box::new(BuyAndHold::new("BTCUSDT".to_string())),
        Box::new(MovingAverageCrossover::new(10, 30, "BTCUSDT".to_string())),
        Box::new(MovingAverageCrossover::new(20, 50, "BTCUSDT".to_string())),
        Box::new(RSIStrategy::new(14, 30.0, 70.0, "BTCUSDT".to_string())),
    ];

    info!("🧪 Testing {} strategies", strategies.len());
    println!("\n{}", "=".repeat(80));

    for strategy in strategies {
        info!("🔄 Testing strategy: {}", strategy.name());
        
        match strategy.generate_signals(&btc_candles) {
            Ok(signals) => {
                info!("📡 Generated {} trading signals", signals.len());
                
                match engine.run_backtest(&btc_candles, &signals) {
                    Ok(result) => {
                        println!("\n🎯 Strategy: {}", strategy.name());
                        result.print_summary();
                        
                        // Save detailed results
                        save_backtest_results(&result, strategy.name()).await?;
                    }
                    Err(e) => {
                        error!("❌ Backtest failed for {}: {}", strategy.name(), e);
                    }
                }
            }
            Err(e) => {
                error!("❌ Signal generation failed for {}: {}", strategy.name(), e);
            }
        }
        
        println!("\n{}", "-".repeat(80));
    }

    info!("✅ Backtesting complete!");
    info!("📁 Results saved to data/processed/backtest_results_*.json");

    Ok(())
}

async fn load_existing_data() -> Result<Vec<ai_trading_system::Candle>> {
    // Look for the most recent data file
    let data_dir = "data/raw";
    
    if !std::path::Path::new(data_dir).exists() {
        return Err(anyhow::anyhow!("Data directory not found"));
    }

    let mut entries = std::fs::read_dir(data_dir)?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry.path().extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext == "csv")
                .unwrap_or(false)
        })
        .collect::<Vec<_>>();

    entries.sort_by_key(|entry| entry.metadata().unwrap().modified().unwrap());

    if let Some(latest_file) = entries.last() {
        info!("📂 Loading data from: {:?}", latest_file.path());
        DataCollector::load_from_csv(latest_file.path()).await
    } else {
        Err(anyhow::anyhow!("No CSV files found in data directory"))
    }
}

async fn collect_sample_data() -> Result<Vec<ai_trading_system::Candle>> {
    info!("🔄 Collecting 30 days of sample data for backtesting...");
    
    let collector = DataCollector::new();
    let end_time = chrono::Utc::now();
    let start_time = end_time - chrono::Duration::days(30);

    // Just collect Bitcoin for quick testing
    collector.fetch_historical_data(
        "BTCUSDT", 
        ai_trading_system::Interval::OneHour, 
        start_time, 
        end_time
    ).await
}

async fn save_backtest_results(
    result: &ai_trading_system::BacktestResult, 
    strategy_name: &str
) -> Result<()> {
    // Create processed data directory
    std::fs::create_dir_all("data/processed")?;
    
    let filename = format!(
        "data/processed/backtest_results_{}_{}.json",
        strategy_name.replace(" ", "_").to_lowercase(),
        chrono::Utc::now().format("%Y%m%d_%H%M%S")
    );
    
    let json = serde_json::to_string_pretty(result)?;
    std::fs::write(&filename, json)?;
    
    info!("💾 Saved detailed results to: {}", filename);
    Ok(())
}