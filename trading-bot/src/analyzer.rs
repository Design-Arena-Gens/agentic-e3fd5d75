use crate::{config::Config, models::TokenCandidate};
use anyhow::{Context, Result};
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use tracing::debug;

pub struct RiskAnalyzer {
    client: Client,
    config: Config,
}

impl RiskAnalyzer {
    pub fn new(config: Config) -> Self {
        let client = Client::builder()
            .user_agent("agentic-memecoin-bot/0.1")
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .expect("reqwest client");

        Self { client, config }
    }

    pub async fn score_candidate(&self, candidate: &TokenCandidate) -> Result<f64> {
        let mut score_components = Vec::new();

        score_components.push(self.liquidity_component(candidate));
        score_components.push(self.volume_component(candidate));
        score_components.push(self.order_flow_component(candidate));
        score_components.push(self.marketcap_liquidity_component(candidate));

        if let Some(security) = self
            .fetch_token_security(&candidate.chain_id, &candidate.base_token.address)
            .await?
        {
            score_components.push(self.security_component(&security));

            if security.is_honeypot.unwrap_or(false) {
                return Ok(0.0);
            }

            if let Some(tax) = security.sell_tax {
                if tax > self.config.max_tax_percent {
                    return Ok(0.0);
                }
            }
            if let Some(tax) = security.buy_tax {
                if tax > self.config.max_tax_percent {
                    return Ok(0.0);
                }
            }
        }

        let mut score = score_components.iter().copied().sum::<f64>();

        // Normalize by weight sum
        let weights = score_components.len().max(1) as f64;
        score /= weights;

        Ok(score.clamp(0.0, 1.0))
    }

    fn liquidity_component(&self, candidate: &TokenCandidate) -> f64 {
        let liq = candidate.liquidity_usd;
        let min = self.config.min_liquidity_usd;
        logistic(liq / (min + liq), 0.35)
    }

    fn volume_component(&self, candidate: &TokenCandidate) -> f64 {
        let volume = candidate.volume_24h_usd;
        let min = self.config.min_volume_24h_usd;
        logistic(volume / (volume + min), 0.25)
    }

    fn order_flow_component(&self, candidate: &TokenCandidate) -> f64 {
        let dominance = candidate.dominance_ratio();
        let signal = (dominance - 1.0).tanh();
        0.2 * ((signal + 1.0) / 2.0)
    }

    fn marketcap_liquidity_component(&self, candidate: &TokenCandidate) -> f64 {
        let Some(fdv) = candidate.fdv else {
            return 0.05;
        };

        if candidate.liquidity_usd <= 0.0 || fdv <= 0.0 {
            return 0.05;
        }

        let ratio = candidate.liquidity_usd / fdv;
        let bounded = ratio.clamp(0.0, 0.6) / 0.6;
        0.2 * bounded
    }

    fn security_component(&self, security: &TokenSecurityPayload) -> f64 {
        let mut score: f64 = 0.2;

        if security.is_open_source.unwrap_or(false) {
            score += 0.05;
        }
        if security.is_proxy.unwrap_or(false) {
            score -= 0.1;
        }
        if security.owner_balance.unwrap_or(0.0) > 0.05 {
            score -= 0.15;
        }
        if security.is_mintable.unwrap_or(false) {
            score -= 0.2;
        }
        if security.can_take_back_ownership.unwrap_or(false) {
            score -= 0.2;
        }
        if security.is_blacklisted.unwrap_or(false) {
            score -= 0.3;
        }
        if security.personal_slippage_modifiable.unwrap_or(false) {
            score -= 0.2;
        }

        score.clamp(0.0, 0.3)
    }

    async fn fetch_token_security(
        &self,
        chain: &str,
        address: &ethers::types::Address,
    ) -> Result<Option<TokenSecurityPayload>> {
        let chain_id = chain_to_goplus(chain)?;
        let url = format!(
            "https://api.gopluslabs.io/api/v1/token_security/{chain_id}?contract_addresses={}",
            format!("{:#x}", address)
        );

        let resp = self
            .client
            .get(url)
            .send()
            .await
            .context("Failed to call GoPlus token security api")?
            .error_for_status()
            .context("GoPlus returned error")?;

        let payload: TokenSecurityResponse = resp
            .json()
            .await
            .context("Failed to decode GoPlus payload")?;

        let Some(map) = payload.result else {
            return Ok(None);
        };

        let key = format!("{:#x}", address);
        let Some(entry) = map.get(&key) else {
            return Ok(None);
        };

        debug!(
            token = key,
            honeypot = ?entry.is_honeypot,
            owner_percent = ?entry.owner_balance,
            "Security payload"
        );

        Ok(Some(entry.clone()))
    }
}

#[derive(Debug, Deserialize)]
struct TokenSecurityResponse {
    code: i32,
    message: Option<String>,
    result: Option<HashMap<String, TokenSecurityPayload>>,
}

#[derive(Debug, Deserialize, Clone)]
struct TokenSecurityPayload {
    #[serde(default)]
    is_honeypot: Option<bool>,
    #[serde(default)]
    owner_balance: Option<f64>,
    #[serde(default)]
    buy_tax: Option<f64>,
    #[serde(default)]
    sell_tax: Option<f64>,
    #[serde(default)]
    is_open_source: Option<bool>,
    #[serde(default)]
    can_take_back_ownership: Option<bool>,
    #[serde(default)]
    personal_slippage_modifiable: Option<bool>,
    #[serde(default)]
    is_proxy: Option<bool>,
    #[serde(default)]
    is_blacklisted: Option<bool>,
    #[serde(default)]
    is_mintable: Option<bool>,
}

fn chain_to_goplus(chain: &str) -> Result<&'static str> {
    match chain {
        "ethereum" => Ok("1"),
        "bsc" => Ok("56"),
        "polygon" => Ok("137"),
        "arbitrum" => Ok("42161"),
        "base" => Ok("8453"),
        other => Err(anyhow::anyhow!("Unsupported chain for GoPlus {other}")),
    }
}

fn logistic(value: f64, weight: f64) -> f64 {
    let exp = (-10.0 * (value - 0.5)).exp();
    let sig = 1.0 / (1.0 + exp);
    weight * sig
}
