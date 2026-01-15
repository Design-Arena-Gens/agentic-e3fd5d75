mod analyzer;
mod config;
mod models;
mod scanner;
mod trader;

use analyzer::RiskAnalyzer;
use config::Config;
use models::TokenCandidate;
use scanner::dexscreener::DexScreenerScanner;
use tokio::time::{Duration, sleep};
use tracing::{error, info};
use trader::TradeExecutor;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_target(false)
        .init();

    let config = Config::from_env()?;
    let scanner = DexScreenerScanner::new(config.clone());
    let analyzer = RiskAnalyzer::new(config.clone());
    let trader = TradeExecutor::connect(config.clone()).await?;

    info!("Trading bot started on {}", config.primary_chain);

    loop {
        match execute_cycle(&scanner, &analyzer, &trader, &config).await {
            Ok(_) => info!("Cycle complete"),
            Err(err) => error!(error = ?err, "Cycle failed"),
        }

        sleep(Duration::from_secs(config.scan_interval_seconds)).await;
    }
}

async fn execute_cycle(
    scanner: &DexScreenerScanner,
    analyzer: &RiskAnalyzer,
    trader: &TradeExecutor,
    config: &Config,
) -> anyhow::Result<()> {
    let candidates = scanner.fetch_new_pairs().await?;
    info!("Fetched {} new pairs", candidates.len());

    let mut actionable: Vec<(TokenCandidate, f64)> = Vec::new();

    for candidate in candidates {
        match analyzer.score_candidate(&candidate).await {
            Ok(score) if score >= config.minimum_score => {
                info!(
                    token = %candidate.base_token.address,
                    score,
                    "Candidate passed evaluation"
                );
                actionable.push((candidate, score));
            }
            Ok(score) => {
                info!(
                    token = %candidate.base_token.address,
                    score,
                    "Candidate skipped on low score"
                );
            }
            Err(err) => {
                error!(
                    token = %candidate.base_token.address,
                    error = ?err,
                    "Scoring failed"
                );
            }
        }
    }

    actionable.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    for (candidate, score) in actionable.into_iter().take(config.max_positions_per_cycle) {
        info!(
            token = %candidate.base_token.address,
            score,
            "Attempting entry"
        );

        if let Err(err) = trader
            .execute_entry(&candidate, config.trade_amount_eth, config.max_slippage_bps)
            .await
        {
            error!(
                token = %candidate.base_token.address,
                error = ?err,
                "Entry failed"
            );
        } else {
            info!(token = %candidate.base_token.address, "Trade executed");
        }
    }

    Ok(())
}
