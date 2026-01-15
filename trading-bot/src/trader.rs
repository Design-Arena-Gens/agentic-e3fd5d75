use crate::{config::Config, models::TokenCandidate};
use anyhow::{Context, Result};
use ethers::prelude::*;
use std::sync::Arc;
use tokio::time::Duration;
use tracing::{info, warn};

abigen!(
    UniswapV2Router,
    r#"[
        function getAmountsOut(uint amountIn, address[] calldata path) external view returns (uint[] memory amounts)
        function swapExactETHForTokensSupportingFeeOnTransferTokens(uint amountOutMin, address[] calldata path, address to, uint deadline) external payable
        function swapExactTokensForETHSupportingFeeOnTransferTokens(uint amountIn, uint amountOutMin, address[] calldata path, address to, uint deadline) external
    ]"#,
);

abigen!(
    Erc20,
    r#"[
        function balanceOf(address owner) external view returns (uint256)
        function decimals() external view returns (uint8)
        function approve(address spender, uint256 value) external returns (bool)
        function allowance(address owner, address spender) external view returns (uint256)
    ]"#,
);

type SignerClient = SignerMiddleware<Provider<Http>, LocalWallet>;

pub struct TradeExecutor {
    config: Config,
    client: Arc<SignerClient>,
    router: UniswapV2Router<SignerClient>,
}

impl TradeExecutor {
    pub async fn connect(config: Config) -> Result<Self> {
        let provider = Provider::<Http>::try_from(config.rpc_url.clone())
            .context("Failed to create provider")?
            .interval(Duration::from_millis(400));

        let chain_id = provider
            .get_chainid()
            .await
            .context("Failed to fetch chain id")?
            .as_u64();

        let wallet: LocalWallet = config
            .private_key
            .parse::<LocalWallet>()
            .context("Invalid private key")?
            .with_chain_id(chain_id);

        let client = Arc::new(SignerMiddleware::new(provider, wallet));
        let router = UniswapV2Router::new(config.dex_router, client.clone());

        Ok(Self {
            config,
            client,
            router,
        })
    }

    pub async fn execute_entry(
        &self,
        candidate: &TokenCandidate,
        amount_eth: f64,
        max_slippage_bps: u64,
    ) -> Result<()> {
        let amount_in = ethers::utils::parse_ether(amount_eth).context("Invalid ETH quantity")?;
        let path = vec![self.config.weth_address, candidate.base_token.address];
        let expected: Vec<U256> = self
            .router
            .get_amounts_out(amount_in, path.clone())
            .call()
            .await
            .context("Failed to quote path")?;

        let out_min = expected
            .last()
            .copied()
            .ok_or_else(|| anyhow::anyhow!("Router returned empty path"))?;

        let amount_out_min = apply_slippage(out_min, max_slippage_bps);

        let deadline = (chrono::Utc::now() + chrono::Duration::seconds(120)).timestamp() as u64;

        let call = self
            .router
            .swap_exact_eth_for_tokens_supporting_fee_on_transfer_tokens(
                amount_out_min,
                path,
                self.config.wallet_address,
                deadline.into(),
            )
            .value(amount_in)
            .gas(3_000_000u64);

        let pending = call
            .send()
            .await
            .context("Failed to submit swap transaction")?;

        info!(
            hash = %format!("{:#x}", pending.tx_hash()),
            token = %candidate.base_token.address,
            "Swap initiated"
        );

        let receipt = pending
            .await
            .context("Awaiting swap transaction")?
            .context("Swap reverted")?;

        info!(
            hash = %format!("{:#x}", receipt.transaction_hash),
            status = receipt
                .status
                .map(|s| s.as_u64())
                .unwrap_or_default(),
            "Entry transaction confirmed"
        );

        Ok(())
    }

    pub async fn execute_exit(
        &self,
        token: Address,
        share_to_sell: f64,
        max_slippage_bps: u64,
    ) -> Result<()> {
        let erc20 = Erc20::new(token, self.client.clone());
        let balance = erc20
            .balance_of(self.config.wallet_address)
            .await
            .context("Failed to read balance")?;

        if balance.is_zero() {
            warn!(token = %token, "No balance to exit");
            return Ok(());
        }

        let amount_in = mul_ratio(balance, share_to_sell);

        let allowance = erc20
            .allowance(self.config.wallet_address, self.config.dex_router)
            .await
            .context("Failed to fetch allowance")?;

        if allowance < amount_in {
            erc20
                .approve(self.config.dex_router, U256::MAX)
                .send()
                .await
                .context("Failed to approve router")?
                .await
                .context("Waiting for approval")?;
        }

        let path = vec![token, self.config.weth_address];
        let amounts_out: Vec<U256> = self
            .router
            .get_amounts_out(amount_in, path.clone())
            .call()
            .await
            .context("Failed to quote exit path")?;

        let last = *amounts_out
            .last()
            .ok_or_else(|| anyhow::anyhow!("Router returned empty exit path"))?;

        let min_out = apply_slippage(last, max_slippage_bps);
        let deadline = (chrono::Utc::now() + chrono::Duration::seconds(120)).timestamp() as u64;

        let call = self
            .router
            .swap_exact_tokens_for_eth_supporting_fee_on_transfer_tokens(
                amount_in,
                min_out,
                path,
                self.config.wallet_address,
                deadline.into(),
            )
            .gas(3_000_000u64);

        let pending = call
            .send()
            .await
            .context("Failed to submit exit transaction")?;

        info!(hash = %format!("{:#x}", pending.tx_hash()), token = %format!("{:#x}", token), "Exit initiated");

        let receipt = pending
            .await
            .context("Awaiting exit transaction")?
            .context("Exit reverted")?;

        info!(
            hash = %format!("{:#x}", receipt.transaction_hash),
            status = receipt
                .status
                .map(|s| s.as_u64())
                .unwrap_or_default(),
            "Exit confirmed"
        );

        Ok(())
    }

    pub async fn refresh_gas_price(&self) -> Result<U256> {
        let price = self
            .client
            .provider()
            .get_gas_price()
            .await
            .context("Failed to fetch gas price")?;
        Ok(price)
    }

    pub async fn portfolio_balance(&self) -> Result<U256> {
        let balance = self
            .client
            .get_balance(self.config.wallet_address, None)
            .await
            .context("Failed to get balance")?;
        Ok(balance)
    }
}

fn apply_slippage(amount: U256, max_slippage_bps: u64) -> U256 {
    let bps = 10_000u64.saturating_sub(max_slippage_bps);
    amount * U256::from(bps) / U256::from(10_000u64)
}

fn mul_ratio(value: U256, ratio: f64) -> U256 {
    let scaled = (ratio * 1_000_000.0) as u64;
    value * U256::from(scaled) / U256::from(1_000_000u64)
}
