use ai_trading_system::data::binance_us_collector::BinanceUSCollector;
use ai_trading_system::Interval;
use anyhow::Result;
use chrono::{Utc, Duration};
use tracing::{info, error};
use tracing_subscriber;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging with more detail
    tracing_subscriber::fmt()
        .with_env_filter("ai_trading_system=info,improved_data_collector=info")
        .with_target(false)
        .with_thread_ids(false)
        .with_file(false)
        .init();

    info!("🚀 Starting FULL Historical Data Collection (Binance.us)");
    info!("📋 This collector respects Binance.us rate limits properly");

    let collector = BinanceUSCollector::new();

    // Define the symbols we want to collect data for
    let symbols = vec![
        "BTCUSDT",   // Bitcoin
        "ETHUSDT",   // Ethereum
        "ADAUSDT",   // Cardano
        "SOLUSDT",   // Solana
        "DOTUSDT",   // Polkadot
        "LINKUSDT",  // Chainlink
        "MATICUSDT", // Polygon
        "AVAXUSDT",  // Avalanche
    ];

    // Define time range - 2 full years
    let end_time = Utc::now();
    let start_time = end_time - Duration::days(365 * 2);

    info!("📅 Collection Parameters:");
    info!("  📊 Symbols: {:?}", symbols);
    info!("  📈 Interval: 1 hour");
    info!("  📅 Start: {}", start_time.format("%Y-%m-%d %H:%M UTC"));
    info!("  📅 End: {}", end_time.format("%Y-%m-%d %H:%M UTC"));
    info!("  ⏱️  Expected duration: 45-60 minutes");

    // Calculate expected data points
    let hours_in_range = (end_time - start_time).num_hours();
    let expected_candles_per_symbol = hours_in_range as usize;
    let total_expected_candles = expected_candles_per_symbol * symbols.len();

    info!("📊 Expected Data:");
    info!("  🕐 Hours in range: {}", hours_in_range);
    info!("  📈 Candles per symbol: ~{}", expected_candles_per_symbol);
    info!("  💾 Total candles: ~{}", total_expected_candles);
    info!("  📁 Estimated file size: ~{}MB", total_expected_candles / 1000);

    let start_collection = std::time::Instant::now();

    // Collect data for all symbols
    info!("🔄 Starting collection...");
    let all_candles = match collector
        .fetch_multiple_symbols(&symbols, Interval::OneHour, start_time, end_time)
        .await
    {
        Ok(candles) => {
            let collection_duration = start_collection.elapsed();
            info!("🎉 Collection complete in {:.1} minutes!", 
                  collection_duration.as_secs_f64() / 60.0);
            candles
        }
        Err(e) => {
            error!("❌ Collection failed: {}", e);
            return Err(e);
        }
    };

    // Save to CSV file with timestamp
    let filename = format!("data/raw/full_market_data_{}.csv", 
                          Utc::now().format("%Y%m%d_%H%M%S"));
    
    info!("💾 Saving to: {}", filename);
    BinanceUSCollector::save_to_csv(&all_candles, &filename).await?;

    // Print comprehensive statistics
    print_collection_statistics(&all_candles, &symbols, start_collection.elapsed());

    info!("✅ Full historical data collection complete!");
    info!("📁 Data saved to: {}", filename);

    Ok(())
}

fn print_collection_statistics(
    candles: &[ai_trading_system::Candle], 
    symbols: &[&str],
    collection_duration: std::time::Duration
) {
    if candles.is_empty() {
        return;
    }

    info!("📊 Collection Statistics:");
    info!("═══════════════════════════════════════════════════════════");
    
    // Overall stats
    info!("⏱️  Collection time: {:.1} minutes", collection_duration.as_secs_f64() / 60.0);
    info!("📈 Total candles: {}", candles.len());
    info!("📁 File size: ~{:.1}MB", candles.len() as f64 / 1000.0);

    // Per-symbol breakdown
    let mut symbol_stats = std::collections::HashMap::new();
    let mut price_ranges = std::collections::HashMap::new();
    
    for candle in candles {
        *symbol_stats.entry(candle.symbol.clone()).or_insert(0) += 1;
        
        let (min, max) = price_ranges
            .entry(candle.symbol.clone())
            .or_insert((candle.close, candle.close));
        
        *min = min.min(candle.close);
        *max = max.max(candle.close);
    }

    info!("💰 Per-Symbol Statistics:");
    for symbol in symbols {
        if let Some(count) = symbol_stats.get(*symbol) {
            if let Some((min_price, max_price)) = price_ranges.get(*symbol) {
                let variation = max_price / min_price;
                info!("  📊 {}: {} candles, ${:.4} - ${:.4} ({:.2}x range)", 
                      symbol, count, min_price, max_price, variation);
            }
        } else {
            info!("  ❌ {}: No data collected", symbol);
        }
    }

    // Time range analysis
    let first_candle = candles.first().unwrap();
    let last_candle = candles.last().unwrap();
    let actual_time_span = last_candle.timestamp - first_candle.timestamp;
    
    info!("📅 Time Range:");
    info!("  📅 First candle: {}", first_candle.timestamp.format("%Y-%m-%d %H:%M UTC"));
    info!("  📅 Last candle: {}", last_candle.timestamp.format("%Y-%m-%d %H:%M UTC"));
    info!("  📏 Actual span: {} days ({:.1} years)", 
          actual_time_span.num_days(), 
          actual_time_span.num_days() as f64 / 365.25);

    // Data quality assessment
    let expected_per_symbol = actual_time_span.num_hours() as usize;
    let actual_avg_per_symbol = candles.len() / symbols.len();
    let completeness = actual_avg_per_symbol as f64 / expected_per_symbol as f64 * 100.0;
    
    info!("✅ Data Quality:");
    info!("  📊 Expected per symbol: ~{} candles", expected_per_symbol);
    info!("  📈 Actual average: {} candles per symbol", actual_avg_per_symbol);
    info!("  ✅ Completeness: {:.1}%", completeness);

    if completeness > 95.0 {
        info!("🎉 Excellent data quality!");
    } else if completeness > 80.0 {
        info!("👍 Good data quality");
    } else {
        info!("⚠️  Consider re-running collection for missing data");
    }

    info!("═══════════════════════════════════════════════════════════");
    info!("🎯 Ready for AI training with {} high-quality data points!", candles.len());
}