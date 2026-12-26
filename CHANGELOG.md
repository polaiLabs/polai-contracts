# Changelog

All notable changes to **Polai Smart Contracts (Stellar Soroban)** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-26

### Added
- Non-custodial binary parimutuel prediction market contract on Stellar Soroban (`contracts/prediction-market`).
- Real SEP-41 / Stellar Asset Contract (SAC) token escrow transfers on `place_bet` and `claim_winnings` with checks-effects-interactions and checked `i128` arithmetic.
- Admin WASM upgradeability (`upgrade(new_wasm_hash)`) and emergency pause circuit breaker (`set_paused`) preserving settlement and claims.
- Composable on-chain read views: `get_market_odds`, `get_payout_preview`, `list_markets`, `get_escrow_balance`, `get_token`, and `get_admin`.
- Automatic instance and persistent ledger storage TTL extensions and structured indexer events (`mkt_new`, `bet_new`, `mkt_res`, `mkt_clm`).
- Live Stellar Testnet deployment (`CBKKIIGUXVIZIUTTLGDF4M3AQB3724RHIWDG62T3MS7MVCAJPJVDX73L`) with Native XLM SAC escrow and 4 seeded Stellar ecosystem markets.
- Full Soroban unit test suite, CI workflow (`cargo fmt`, `clippy`, `test`, WASM build), `SECURITY.md`, and contributor templates.
