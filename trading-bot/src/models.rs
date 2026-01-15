use ethers::types::Address;
use serde::Deserialize;

#[derive(Debug, Deserialize, Clone)]
pub struct DexScreenerResponse {
    #[serde(default)]
    pub pairs: Vec<DexScreenerPair>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct DexScreenerPair {
    #[serde(rename = "chainId")]
    pub chain_id: String,
    #[serde(rename = "dexId")]
    pub dex_id: Option<String>,
    #[serde(rename = "pairAddress")]
    pub pair_address: String,
    #[serde(rename = "baseToken")]
    pub base_token: DexScreenerToken,
    #[serde(rename = "quoteToken")]
    pub quote_token: DexScreenerToken,
    #[serde(rename = "priceUsd")]
    pub price_usd: Option<String>,
    pub fdv: Option<f64>,
    #[serde(default)]
    pub liquidity: DexScreenerLiquidity,
    #[serde(default)]
    pub volume: DexScreenerVolume,
    #[serde(default)]
    pub txns: DexScreenerTxns,
    #[serde(default)]
    pub info: DexScreenerInfo,
}

#[derive(Debug, Deserialize, Clone)]
pub struct DexScreenerToken {
    pub address: String,
    pub name: Option<String>,
    pub symbol: Option<String>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct DexScreenerLiquidity {
    pub usd: Option<f64>,
    pub base: Option<f64>,
    pub quote: Option<f64>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct DexScreenerVolume {
    #[serde(rename = "h24")]
    pub h24: Option<f64>,
    #[serde(rename = "h6")]
    pub h6: Option<f64>,
    #[serde(rename = "h1")]
    pub h1: Option<f64>,
    #[serde(rename = "m5")]
    pub m5: Option<f64>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct DexScreenerTxns {
    #[serde(rename = "m5")]
    pub m5: Option<DexScreenerTxnWindow>,
    #[serde(rename = "h1")]
    pub h1: Option<DexScreenerTxnWindow>,
    #[serde(rename = "h6")]
    pub h6: Option<DexScreenerTxnWindow>,
    #[serde(rename = "h24")]
    pub h24: Option<DexScreenerTxnWindow>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct DexScreenerTxnWindow {
    pub buys: Option<f64>,
    pub sells: Option<f64>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct DexScreenerInfo {
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub websites: Vec<DexScreenerExternalLink>,
    #[serde(default)]
    pub socials: Vec<DexScreenerExternalLink>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct DexScreenerExternalLink {
    pub label: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AssetMetadata {
    pub address: Address,
    pub symbol: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TokenCandidate {
    pub chain_id: String,
    pub dex: String,
    pub pair_address: Address,
    pub base_token: AssetMetadata,
    pub quote_token: AssetMetadata,
    pub price_usd: f64,
    pub fdv: Option<f64>,
    pub liquidity_usd: f64,
    pub liquidity_base: f64,
    pub volume_24h_usd: f64,
    pub buys_5m: f64,
    pub sells_5m: f64,
    pub buys_1h: f64,
    pub sells_1h: f64,
    pub info: DexScreenerInfo,
}

impl TokenCandidate {
    pub fn dominance_ratio(&self) -> f64 {
        let buys = self.buys_5m.max(0.1);
        let sells = self.sells_5m.max(0.1);
        buys / sells
    }
}
