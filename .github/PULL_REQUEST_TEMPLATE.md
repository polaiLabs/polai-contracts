## Summary
<!-- Briefly describe what this PR changes and why -->

## Linked Issue
Closes #

## Stellar / Soroban Impact
- [ ] Preserves SEP-41 / SAC token escrow invariants and checked arithmetic
- [ ] Storage TTLs extended for new or mutated instance/persistent keys
- [ ] Event schema changes (if any) are documented for `polai-backend`

## Verification Checklist
- [ ] `cargo fmt --check` passes
- [ ] `cargo clippy --all-targets -- -D warnings` passes
- [ ] `cargo test` passes with new unit tests covering the change
- [ ] `cargo build --target wasm32v1-none --release` succeeds
- [ ] Targeting the `dev` branch
