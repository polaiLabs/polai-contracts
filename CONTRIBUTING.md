# Contributing to Polai Smart Contracts (Stellar Soroban)

Thank you for your interest in contributing to **Polai on Stellar**! This repository hosts the Soroban smart contracts powering Stellar-native binary prediction markets with SEP-41 / SAC token escrow.

## Prerequisites
- [Rust toolchain](https://rustup.rs/) (stable)
- `wasm32v1-none` / `wasm32-unknown-unknown` targets:
  ```bash
  rustup target add wasm32v1-none wasm32-unknown-unknown
  ```
- [Stellar CLI](https://developers.stellar.org/docs/tools/developer-tools/cli/stellar-cli):
  ```bash
  cargo install --locked stellar-cli
  ```

## Local Development & Testing
```bash
# Clone the repository (default branch: dev)
git clone https://github.com/polaiLabs/polai-contracts.git
cd polai-contracts

# Format, lint, and run unit + SEP-41 SAC escrow tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Build optimized Soroban WASM binary
stellar contract build
```

## Pull Request & Stellar Wave Guidelines
We welcome contributions through the **Drips Wave (Stellar Wave)** program:

- Target all Pull Requests against the **`dev`** branch.
- Browse open issues labeled **`Stellar Wave`** or **`good first issue`**.
- Keep all smart contract features grounded in Stellar & Soroban standards (SEP-41 tokens, SAC assets, persistent TTL management, structured Soroban events, checked arithmetic).
- Ensure `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` pass cleanly before requesting review.
