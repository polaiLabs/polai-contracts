# Polai: Prediction Market Smart Contracts

Decentralized, non-custodial binary prediction market protocol with collateralized token escrow built on **Stellar Soroban**.

## Features
- **Collateralized Token Escrow**: Transfers Soroban SAC/token collateral into contract escrow on `place_bet` and releases payouts atomically on `claim_winnings` (checks-effects-interactions).
- **Parimutuel Shared Pool**: Fully collateralized, zero-insolvency risk with checked arithmetic.
- **Fair Settlement & Refunds**: Proportional payouts calculated on-chain (`(bet * total_pool) / winning_pool`), plus 100% refunds when resolved as `Invalid`.
- **Dispute-Aware Resolution**: Designated market resolver and protocol admin override safeguards.
- **Audit-Ready**: Persistent & instance storage TTL extension and structured Soroban event streams (`mkt_new`, `bet_new`, `mkt_res`, `mkt_clm`) for indexers.

## Deployed Contract (Stellar Testnet)
- **Contract ID**: `CCK3DKDEZLS3LN2ROMBWSMTQKZTB7WADUWFYRGH4HYONVRFPMBOYYSDO`
- **Collateral Token (Native XLM SAC)**: `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`
- **Admin & Resolver**: `GCBC42NQP56ZHPWYFR3GRET2B4ATHMK3UJPVP7ETVHJ73XFJVNEB24PM`
- **Explorer**: [Stellar Expert Explorer](https://stellar.expert/explorer/testnet/contract/CCK3DKDEZLS3LN2ROMBWSMTQKZTB7WADUWFYRGH4HYONVRFPMBOYYSDO)
- **Stellar Lab**: [Stellar Lab Contract](https://lab.stellar.org/r/testnet/contract/CCK3DKDEZLS3LN2ROMBWSMTQKZTB7WADUWFYRGH4HYONVRFPMBOYYSDO)

## Contract Interface
- `init(admin, token)` — One-time initialization of protocol admin and collateral SAC token address
- `create_market(creator, resolver, title, description, deadline)` — Creates a new binary market and emits `mkt_new`
- `place_bet(user, market_id, outcome_choice, amount)` — Transfers collateral from `user` into contract escrow and emits `bet_new`
- `resolve_market(caller, market_id, winning_outcome)` — Resolves market as `Yes` (1), `No` (2), or `Invalid` (3) and emits `mkt_res`
- `claim_winnings(user, market_id)` — Transfers parimutuel payout or refund from escrow to `user` and emits `mkt_clm`
- Read views: `get_market`, `get_bet`, `get_market_count`, `get_admin`, `get_token`, `get_escrow_balance`

## Build & Test
```bash
# Run unit & escrow integration tests
cargo test

# Lint & formatting
cargo fmt --check
cargo clippy --all-targets -- -D warnings

# Build optimized WASM bytecode
stellar contract build
```

## Structure
- `contracts/prediction-market/src/lib.rs` - Core contract logic, token escrow & storage structures
- `contracts/prediction-market/src/test.rs` - Token escrow lifecycle, refund & edge-case test suite
