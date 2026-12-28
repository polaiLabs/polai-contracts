<p align="left">
  <img src="./.github/assets/polai-logo.svg" alt="Polai on Stellar" width="64" height="64" />
</p>

# Polai on Stellar — Soroban Prediction Market Smart Contracts

[![Contracts CI](https://github.com/polaiLabs/polai-contracts/actions/workflows/ci.yml/badge.svg?branch=dev)](https://github.com/polaiLabs/polai-contracts/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-fdda24.svg)](./LICENSE)
[![Built on Stellar Soroban](https://img.shields.io/badge/Built%20on-Stellar%20Soroban-000000.svg?logo=stellar)](https://stellar.org/soroban)

Decentralized, non-custodial binary parimutuel prediction market protocol built natively on **Stellar Soroban** with **SEP-41 / Stellar Asset Contract (SAC)** token escrow.

## Architecture on Stellar

```mermaid
flowchart LR
  W["Stellar Wallets\n(Freighter / Albedo / xBull)"] -->|Sign Soroban TX| RPC["Soroban RPC"]
  RPC -->|Invoke| PM["PredictionMarketContract\n(Soroban WASM)"]
  PM -->|SEP-41 transfer| SAC["Stellar Asset Contract\n(XLM / USDC Escrow)"]
  PM -->|Emit XDR Events\nmkt_new / bet_new / mkt_res / mkt_clm| IDX["polai-backend\n(Go Soroban Indexer)"]
  IDX -->|REST API| UI["polai-frontend\n(Next.js Web Client)"]
```

## Features
- **SEP-41 / SAC Token Escrow**: Pulls Stellar collateral (`XLM`, `USDC`, or any SEP-41 asset) into contract escrow on `place_bet` and pays out atomically on `claim_winnings` using checks-effects-interactions.
- **Parimutuel Shared Pools**: Fully collateralized zero-insolvency accounting with checked `i128` arithmetic and 100% refunds on `Invalid` resolutions.
- **Upgradeable & Circuit-Breaker Protected**: Admin-gated Soroban WASM `upgrade(new_wasm_hash)` and `set_paused(bool)` pause guard (claims remain open so user collateral is never trapped).
- **Composable On-Chain Views**: `get_market_odds` (basis-point implied odds), `get_payout_preview`, `list_markets` pagination, and `get_escrow_balance`.
- **Audit-Ready Storage & Events**: Automatic instance/persistent ledger TTL extensions and structured Soroban event streams (`mkt_new`, `bet_new`, `mkt_res`, `mkt_clm`, `paused`, `upgraded`).

## Live Deployment (Stellar Testnet)
- **Contract ID**: `CBKKIIGUXVIZIUTTLGDF4M3AQB3724RHIWDG62T3MS7MVCAJPJVDX73L`
- **Collateral Token (Native XLM SAC)**: `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`
- **Admin & Resolver**: `GCBC42NQP56ZHPWYFR3GRET2B4ATHMK3UJPVP7ETVHJ73XFJVNEB24PM`
- **Explorer**: [Stellar Expert Explorer](https://stellar.expert/explorer/testnet/contract/CBKKIIGUXVIZIUTTLGDF4M3AQB3724RHIWDG62T3MS7MVCAJPJVDX73L)
- **Stellar Lab**: [Inspect & Invoke in Stellar Lab](https://lab.stellar.org/r/testnet/contract/CBKKIIGUXVIZIUTTLGDF4M3AQB3724RHIWDG62T3MS7MVCAJPJVDX73L)

## Contract Interface
| Function | Description |
|---|---|
| `init(admin, token)` | One-time initialization of protocol admin and SEP-41 / SAC collateral token |
| `create_market(creator, resolver, title, description, deadline)` | Deploys a binary Stellar market and emits `mkt_new` |
| `place_bet(user, market_id, outcome_choice, amount)` | Transfers SEP-41 collateral into escrow and emits `bet_new` |
| `resolve_market(caller, market_id, winning_outcome)` | Settles market as `Yes` (1), `No` (2), or `Invalid` (3) and emits `mkt_res` |
| `claim_winnings(user, market_id)` | Releases proportional parimutuel payout or refund from escrow and emits `mkt_clm` |
| `set_paused(paused)` / `upgrade(new_wasm_hash)` | Admin emergency circuit breaker & Soroban WASM upgrade |
| `get_market`, `list_markets`, `get_market_odds`, `get_payout_preview`, `get_bet`, `get_market_count`, `get_admin`, `get_token`, `get_escrow_balance`, `is_paused` | Read-only Soroban state views |

## Build, Test & Inspect via Stellar CLI
```bash
# Run unit & SEP-41 SAC escrow tests
cargo test

# Verify formatting and Clippy lints
cargo fmt --check
cargo clippy --all-targets -- -D warnings

# Build optimized Soroban WASM
stellar contract build

# Query live Testnet escrow balance
stellar contract invoke \
  --id CBKKIIGUXVIZIUTTLGDF4M3AQB3724RHIWDG62T3MS7MVCAJPJVDX73L \
  --network testnet \
  -- get_escrow_balance
```

## Ecosystem Repositories
- Smart Contracts: [`polaiLabs/polai-contracts`](https://github.com/polaiLabs/polai-contracts)
- Soroban Indexer & Go API: [`polaiLabs/polai-backend`](https://github.com/polaiLabs/polai-backend)
- Next.js Web Client: [`polaiLabs/polai-frontend`](https://github.com/polaiLabs/polai-frontend) ([Live Demo](https://polai-sable.vercel.app))
