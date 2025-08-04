use ai_trading_system::{DataCollector, Interval};
use anyhow::Result;
use chrono::{Utc, Duration};
use tracing::{info, error};
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter("ai_trading_system=info,data_collector=info")
        .init();

    info!("🚀 Starting AI Trading System Data Collector");

    let collector = DataCollector::new();

    // Define the symbols we want to collect data for
    let symbols = vec![
        "BTCUSDT",  // Bitcoin
        "ETHUSDT",  // Ethereum
        "ADAUSDT",  // Cardano
        "SOLUSDT",  // Solana
        "DOTUSDT",  // Polkadot
        "LINKUSDT", // Chainlink
        "MATICUSDT", // Polygon
        "AVAXUSDT", // Avalanche
    ];

    // Define time range - let's get 2 years of hourly data
    let end_time = Utc::now();
    let start_time = end_time - Duration::days(365 * 2); // 2 years back

    info!("📅 Collecting data from {} to {}", start_time, end_time);
    info!("🪙 Symbols: {:?}", symbols);
    info!("⏰ Interval: 1 hour");

    // Collect data for all symbols
    let mut all_candles = Vec::new();
    
    for symbol in &symbols {
        info!("📊 Fetching data for {}", symbol);
        
        match collector
            .fetch_historical_data(symbol, Interval::OneHour, start_time, end_time)
            .await
        {
            Ok(mut candles) => {
                info!("✅ Successfully fetched {} candles for {}", candles.len(), symbol);
                all_candles.append(&mut candles);
            }
            Err(e) => {
                error!("❌ Failed to fetch data for {}: {}", symbol, e);
                // Continue with other symbols
            }
        }

        // Be nice to Binance API - longer delay between symbols
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }

    // Sort all candles by timestamp
    all_candles.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));

    info!("💾 Saving {} total candles to CSV", all_candles.len());

    // Save to CSV file with timestamp
    let filename = format!("data/raw/market_data_{}.csv", 
                          Utc::now().format("%Y%m%d_%H%M%S"));
    
    // Create data directory if it doesn't exist
    std::fs::create_dir_all("data/raw")?;
    
    collector.save_to_csv(&all_candles, &filename).await?;

    info!("✅ Data collection complete!");
    info!("📁 Data saved to: {}", filename);
    info!("📈 Total candles collected: {}", all_candles.len());
    
    // Print some statistics
    print_data_statistics(&all_candles);

    Ok(())
}

fn print_data_statistics(candles: &[ai_trading_system::Candle]) {
    if candles.is_empty() {
        return;
    }

    info!("📊 Data Statistics:");
    
    // Group by symbol
    let mut symbol_counts = std::collections::HashMap::new();
    let mut price_ranges = std::collections::HashMap::new();
    
    for candle in candles {
        *symbol_counts.entry(candle.symbol.clone()).or_insert(0) += 1;
        
        let (min, max) = price_ranges
            .entry(candle.symbol.clone())
            .or_insert((candle.close, candle.close));
        
        *min = min.min(candle.close);
        *max = max.max(candle.close);
    }

    for (symbol, count) in &symbol_counts {
        if let Some((min_price, max_price)) = price_ranges.get(symbol) {
            let variation = max_price / min_price;
            info!("  💰 {}: {} candles, price range: ${:.2} - ${:.2} ({:.2}x variation)", 
                  symbol, count, min_price, max_price, variation);
        }
    }

    // Time range
    let first_timestamp = candles.first().unwrap().timestamp;
    let last_timestamp = candles.last().unwrap().timestamp;
    let time_span = last_timestamp - first_timestamp;
    
    info!("  📅 Time range: {} to {} ({} days)", 
          first_timestamp.format("%Y-%m-%d"),
          last_timestamp.format("%Y-%m-%d"),
          time_span.num_days());

    // Data quality
    let total_expected_per_symbol = time_span.num_hours() as usize;
    let symbols_count = symbol_counts.len();
    let total_expected = total_expected_per_symbol * symbols_count;
    let completeness = candles.len() as f64 / total_expected as f64 * 100.0;
    
    info!("  ✅ Data completeness: {:.1}% ({}/{} expected candles)", 
          completeness, candles.len(), total_expected);
}