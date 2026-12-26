# Security Policy — Polai Stellar Smart Contracts

## Supported Versions
Only the latest deployed Soroban WASM release on `dev` / `main` is actively supported.

## Reporting a Vulnerability
If you discover a smart contract vulnerability (reentrancy, escrow accounting drain, integer overflow, authorization bypass, or storage TTL exhaustion):

1. **Do not** open a public GitHub issue with exploit details.
2. Report privately via GitHub Security Advisories on [`polaiLabs/polai-contracts`](https://github.com/polaiLabs/polai-contracts/security/advisories/new) or contact the maintainers directly.
3. Include reproduction steps (ideally a Soroban `#[test]` case), affected contract functions, and estimated impact.

## Security Safeguards Built In
- **SEP-41 / SAC Token Escrow**: All collateral is held strictly by the contract address with checks-effects-interactions on `claim_winnings`.
- **Checked Arithmetic**: All pool additions, multiplications, and parimutuel divisions use checked `i128` math.
- **Emergency Circuit Breaker**: Admin `set_paused(true)` halts new market creation and deposits while preserving `resolve_market` and `claim_winnings` so user funds are never locked.
- **Controlled Upgrades**: Contract WASM upgrades require explicit `admin.require_auth()`.
