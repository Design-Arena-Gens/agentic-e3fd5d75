use crate::{
    config::Config,
    models::{AssetMetadata, DexScreenerPair, DexScreenerResponse, TokenCandidate},
};
use anyhow::{Context, Result};
use ethers::types::Address;
use reqwest::Client;
use std::collections::HashSet;
use tracing::info;

const DEXSCREENER_BASE: &str = "https://api.dexscreener.com/latest/dex";

pub struct DexScreenerScanner {
    client: Client,
    config: Config,
}

impl DexScreenerScanner {
    pub fn new(config: Config) -> Self {
        let client = Client::builder()
            .user_agent("agentic-memecoin-bot/0.1")
            .build()
            .expect("reqwest client");

        Self { client, config }
    }

    pub async fn fetch_new_pairs(&self) -> Result<Vec<TokenCandidate>> {
        let mut pairs = Vec::new();
        pairs.extend(
            self.fetch_new_pairs_for_chain(&self.config.primary_chain)
                .await?,
        );
        pairs.extend(
            self.fetch_hot_pairs_for_chain(&self.config.primary_chain)
                .await?,
        );

        let mut seen = HashSet::new();
        let mut filtered = Vec::new();

        for pair in pairs {
            if self
                .config
                .blacklist_tokens
                .contains(&pair.base_token.address)
            {
                continue;
            }

            let unique_key = (pair.chain_id.clone(), pair.base_token.address);
            if seen.insert(unique_key) {
                if pair.liquidity_usd >= self.config.min_liquidity_usd
                    && pair.volume_24h_usd >= self.config.min_volume_24h_usd
                {
                    filtered.push(pair);
                }
            }
        }

        info!("Scanner returning {} candidates", filtered.len());
        Ok(filtered)
    }

    async fn fetch_new_pairs_for_chain(&self, chain: &str) -> Result<Vec<TokenCandidate>> {
        let url = format!("{DEXSCREENER_BASE}/new-pairs/{chain}");
        self.load_pairs(&url).await
    }

    async fn fetch_hot_pairs_for_chain(&self, chain: &str) -> Result<Vec<TokenCandidate>> {
        let url = format!("{DEXSCREENER_BASE}/search?q={chain}");
        self.load_pairs(&url).await
    }

    async fn load_pairs(&self, url: &str) -> Result<Vec<TokenCandidate>> {
        let resp = self
            .client
            .get(url)
            .send()
            .await
            .with_context(|| format!("Failed to query {url}"))?
            .error_for_status()
            .with_context(|| format!("Request {url} returned error"))?;

        let data: DexScreenerResponse = resp
            .json()
            .await
            .with_context(|| format!("Failed to decode DexScreener payload from {url}"))?;

        let mut results = Vec::new();

        for pair in data.pairs {
            match Self::pair_to_candidate(&pair) {
                Ok(candidate) => results.push(candidate),
                Err(err) => {
                    tracing::warn!(
                        pair = %pair.pair_address,
                        error = ?err,
                        "Skipping pair due to transformation error"
                    );
                }
            }
        }

        Ok(results)
    }

    fn pair_to_candidate(pair: &DexScreenerPair) -> Result<TokenCandidate> {
        let dex = pair.dex_id.clone().unwrap_or_else(|| "unknown".to_string());
        let pair_address = parse_address(&pair.pair_address)?;
        let base = AssetMetadata {
            address: parse_address(&pair.base_token.address)?,
            symbol: pair.base_token.symbol.clone(),
            name: pair.base_token.name.clone(),
        };
        let quote = AssetMetadata {
            address: parse_address(&pair.quote_token.address)?,
            symbol: pair.quote_token.symbol.clone(),
            name: pair.quote_token.name.clone(),
        };

        let price_usd = pair
            .price_usd
            .as_ref()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        let liquidity_usd = pair.liquidity.usd.unwrap_or(0.0);
        let liquidity_base = pair.liquidity.base.unwrap_or(0.0);
        let volume_24h = pair.volume.h24.unwrap_or(0.0);

        let buys_5m = pair
            .txns
            .m5
            .as_ref()
            .and_then(|t| t.buys)
            .unwrap_or_default();
        let sells_5m = pair
            .txns
            .m5
            .as_ref()
            .and_then(|t| t.sells)
            .unwrap_or_default();
        let buys_1h = pair
            .txns
            .h1
            .as_ref()
            .and_then(|t| t.buys)
            .unwrap_or_default();
        let sells_1h = pair
            .txns
            .h1
            .as_ref()
            .and_then(|t| t.sells)
            .unwrap_or_default();

        Ok(TokenCandidate {
            chain_id: pair.chain_id.clone(),
            dex,
            pair_address,
            base_token: base,
            quote_token: quote,
            price_usd,
            fdv: pair.fdv,
            liquidity_usd,
            liquidity_base,
            volume_24h_usd: volume_24h,
            buys_5m,
            sells_5m,
            buys_1h,
            sells_1h,
            info: pair.info.clone(),
        })
    }
}

fn parse_address(value: &str) -> Result<Address> {
    value
        .trim()
        .parse()
        .map_err(|_| anyhow::anyhow!("Invalid address {value}"))
}
