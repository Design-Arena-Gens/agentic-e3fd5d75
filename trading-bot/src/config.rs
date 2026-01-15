use anyhow::{Context, Result};
use ethers::types::Address;
use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub rpc_url: String,
    pub websocket_url: Option<String>,
    pub private_key: String,
    pub wallet_address: Address,
    pub primary_chain: String,
    pub dex_router: Address,
    pub weth_address: Address,
    pub scan_interval_seconds: u64,
    pub minimum_score: f64,
    pub min_liquidity_usd: f64,
    pub min_volume_24h_usd: f64,
    pub max_tax_percent: f64,
    pub blacklist_tokens: Vec<Address>,
    pub etherscan_api_key: Option<String>,
    pub honeypot_api_key: Option<String>,
    pub trade_amount_eth: f64,
    pub max_slippage_bps: u64,
    pub max_positions_per_cycle: usize,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let rpc_url = env::var("RPC_URL").context("RPC_URL missing")?;
        let websocket_url = env::var("WS_URL").ok();
        let private_key = env::var("PRIVATE_KEY").context("PRIVATE_KEY missing")?;
        let wallet_address =
            parse_address(&env::var("WALLET_ADDRESS").context("WALLET_ADDRESS missing")?)?;
        let primary_chain = env::var("CHAIN").unwrap_or_else(|_| "ethereum".to_string());
        let dex_router = parse_address(&env::var("DEX_ROUTER").unwrap_or_else(|_| {
            match primary_chain.as_str() {
                "ethereum" => "0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D",
                "base" => "0x4756ff6A547dDCf9cD1aFbc85f0b110DFC0cDAbd", // Uniswap V2 on Base
                "bsc" => "0x10ED43C718714eb63d5aA57B78B54704E256024E",  // PancakeSwap V2
                _ => "0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D",
            }
            .to_string()
        }))?;

        let weth_address = parse_address(&env::var("WRAPPED_NATIVE").unwrap_or_else(|_| {
            match primary_chain.as_str() {
                "ethereum" => "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2",
                "base" => "0x4200000000000000000000000000000000000006",
                "bsc" => "0xBB4CdB9CBd36B01bD1cBaEBF2De08d9173bc095c",
                _ => "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2",
            }
            .to_string()
        }))?;

        let scan_interval_seconds = env::var("SCAN_INTERVAL_SECONDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(45);

        let minimum_score = env::var("MINIMUM_SCORE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.65);

        let min_liquidity_usd = env::var("MIN_LIQUIDITY_USD")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(20_000.0);

        let min_volume_24h_usd = env::var("MIN_VOLUME_24H_USD")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(75_000.0);

        let max_tax_percent = env::var("MAX_TAX_PERCENT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(12.0);

        let blacklist_tokens = env::var("TOKEN_BLACKLIST")
            .unwrap_or_default()
            .split(',')
            .filter_map(|h| {
                let trimmed = h.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    parse_address(trimmed).ok()
                }
            })
            .collect::<Vec<_>>();

        let etherscan_api_key = env::var("ETHERSCAN_API_KEY").ok();
        let honeypot_api_key = env::var("HONEYPOT_API_KEY").ok();

        let trade_amount_eth = env::var("TRADE_AMOUNT_ETH")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.15);

        let max_slippage_bps = env::var("MAX_SLIPPAGE_BPS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(400);

        let max_positions_per_cycle = env::var("MAX_POSITIONS_PER_CYCLE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(2);

        Ok(Self {
            rpc_url,
            websocket_url,
            private_key,
            wallet_address,
            primary_chain,
            dex_router,
            weth_address,
            scan_interval_seconds,
            minimum_score,
            min_liquidity_usd,
            min_volume_24h_usd,
            max_tax_percent,
            blacklist_tokens,
            etherscan_api_key,
            honeypot_api_key,
            trade_amount_eth,
            max_slippage_bps,
            max_positions_per_cycle,
        })
    }
}

fn parse_address(value: &str) -> Result<Address> {
    value
        .trim()
        .parse()
        .map_err(|_| anyhow::anyhow!("Invalid address: {value}"))
}
