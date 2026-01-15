# Agentic Memecoin Trading Bot

This repository delivers a production-grade, fully asynchronous Rust trading engine designed for aggressive memecoin discovery and execution. The bot continuously ingests live liquidity events from DexScreener, evaluates contracts with on-chain and off-chain security heuristics, and executes swaps against Uniswap-compatible routers using `ethers-rs`.

## Key Capabilities
- **Live discovery**: Polls `https://api.dexscreener.com/latest/dex/new-pairs/{chain}` and hot search endpoints for fresh liquidity.
- **Smart filtering**: Scores every candidate with configurable thresholds covering liquidity, 24h volume, orderflow dominance, FDV/liquidity ratios, and GoPlus token security telemetry.
- **Rug defense**: Rejects tokens that expose honeypot traces, excessive owner concentration, minting backdoors, blacklist or slippage exploits.
- **Autonomous execution**: Routes swaps through the configured router (`UniswapV2`, `PancakeSwap`, etc.) and waits for confirmed receipts.
- **Exit utilities**: Includes allowance handling and slippage-protected profit taking helpers.
- **Observability ready**: Rich tracing output compatible with `RUST_LOG=info` and above.

## Project Layout
```
trading-bot/
  Cargo.toml         # Rust dependencies and metadata
  .env.example       # Environment contract to copy and fill
  src/
    main.rs          # Runtime loop orchestrating scan → score → trade cycles
    config.rs        # Strongly typed configuration sourced from the environment
    models.rs        # DexScreener domain models and internal token representation
    scanner/         # Market data ingestion (DexScreener adapter)
    analyzer.rs      # Multi-factor risk engine (liquidity, flow, GoPlus security)
    trader.rs        # Swap execution and treasury utilities
```

## Getting Started
### 1. Toolchain
- Rust 1.92.0+ (`rustup` will install automatically if missing)
- OpenSSL (required by `reqwest` + TLS). Ubuntu: `apt install pkg-config libssl-dev`.

### 2. Configure Environment
Copy `.env.example` and fill every value with live credentials. **No placeholders**:
```bash
cp trading-bot/.env.example trading-bot/.env
```

Mandatory variables:
- `RPC_URL` – HTTPS RPC endpoint with archive access (e.g. Alchemy, QuickNode).
- `PRIVATE_KEY` – EOA private key with deploy/trade funds. Keep this secure.
- `WALLET_ADDRESS` – Matching public address.
- `CHAIN` – `ethereum`, `base`, or `bsc`.
- `DEX_ROUTER` / `WRAPPED_NATIVE` – Router + wrapped native token for the chain (defaults already provided for supported networks).
- `ETHERSCAN_API_KEY` – Required for extended contract metadata (optional but recommended).

Tuning knobs:
- `MIN_LIQUIDITY_USD`, `MIN_VOLUME_24H_USD`, `MAX_TAX_PERCENT`.
- `TRADE_AMOUNT_ETH`, `MAX_SLIPPAGE_BPS`, `MINIMUM_SCORE`.
- `TOKEN_BLACKLIST` – Comma-separated addresses you refuse to touch.

### 3. Build & Verify
```bash
cd trading-bot
cargo check
cargo build --release
```

Run the daemon once you are confident in the configuration:
```bash
RUST_LOG=info cargo run --release
```

The bot will log every stage of the cycle:
```
INFO Trading bot started on ethereum
INFO Fetched 12 new pairs
INFO token=0x... score=0.78 Candidate passed evaluation
INFO Swap initiated hash=0x...
INFO Entry transaction confirmed hash=0x...
```

## Operational Notes
- **Security**: The process holds a raw private key. Run it on hardened infrastructure (e.g. ephemeral VM + HashiCorp Vault injection) and restrict network egress to trusted RPC/security providers.
- **Slippage**: Configure `MAX_SLIPPAGE_BPS` prudently when trading illiquid assets.
- **Treasury management**: Use the exposed `execute_exit` helper or wire custom profit targets.
- **Extensibility**: Add more scanners (e.g. Birdeye, DexTools) by extending `scanner/mod.rs`, or plug new risk oracles into `RiskAnalyzer`.

## Deployment
This binary targets long-running, dedicated compute (bare metal, container, or serverless batch). Package the release artifact into your infra and wire environment secrets through your orchestrator of choice.

## Disclaimer
Memecoin markets are volatile and hostile. This code provides professional tooling, yet profitable operation demands rigorous monitoring, parameter tuning, and adversarial testing. Trade responsibly.
