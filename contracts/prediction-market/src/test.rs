#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{Client as TokenClient, StellarAssetClient},
    Env, String,
};

struct TestContext<'a> {
    env: Env,
    client: PredictionMarketContractClient<'a>,
    contract_id: Address,
    token_id: Address,
    token: TokenClient<'a>,
    token_admin: StellarAssetClient<'a>,
    admin: Address,
    creator: Address,
    resolver: Address,
}

fn setup_test<'a>() -> TestContext<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1000);

    let admin = Address::generate(&env);
    let creator = Address::generate(&env);
    let resolver = Address::generate(&env);

    let token_admin_addr = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(token_admin_addr);
    let token_id = sac.address();
    let token = TokenClient::new(&env, &token_id);
    let token_admin = StellarAssetClient::new(&env, &token_id);

    let contract_id = env.register(PredictionMarketContract, ());
    let client = PredictionMarketContractClient::new(&env, &contract_id);
    client.init(&admin, &token_id);

    TestContext {
        env,
        client,
        contract_id,
        token_id,
        token,
        token_admin,
        admin,
        creator,
        resolver,
    }
}

#[test]
fn test_prediction_market_lifecycle_with_token_escrow() {
    let ctx = setup_test();
    let user1 = Address::generate(&ctx.env);
    let user2 = Address::generate(&ctx.env);
    let user3 = Address::generate(&ctx.env);

    ctx.token_admin.mint(&user1, &1000);
    ctx.token_admin.mint(&user2, &1000);
    ctx.token_admin.mint(&user3, &1000);

    assert_eq!(ctx.client.get_admin(), ctx.admin);
    assert_eq!(ctx.client.get_token(), ctx.token_id);
    assert_eq!(ctx.client.get_escrow_balance(), 0);
    assert!(!ctx.client.is_paused());

    let market_id = ctx.client.create_market(
        &ctx.creator,
        &ctx.resolver,
        &String::from_str(&ctx.env, "Will Stellar Soroban surpass 50M invocations?"),
        &String::from_str(&ctx.env, "Resolves YES on Stellar Horizon & RPC metrics"),
        &5000,
    );
    assert_eq!(market_id, 1);
    assert_eq!(ctx.client.get_market_count(), 1);

    // Default odds before liquidity are 50/50 (5000 bps each)
    let initial_odds = ctx.client.get_market_odds(&market_id);
    assert_eq!(initial_odds.yes_bps, 5000);
    assert_eq!(initial_odds.no_bps, 5000);

    // user1 bets 100 on YES, then adds another 100 on YES (total 200 YES)
    ctx.client.place_bet(&user1, &market_id, &1, &100);
    ctx.client.place_bet(&user1, &market_id, &1, &100);
    // user2 bets 200 on YES (total YES = 400)
    ctx.client.place_bet(&user2, &market_id, &1, &200);
    // user3 bets 600 on NO (total NO = 600, total pool = 1000)
    ctx.client.place_bet(&user3, &market_id, &2, &600);

    // Verify implied basis-point odds (40% YES / 60% NO) and live payout preview
    let odds = ctx.client.get_market_odds(&market_id);
    assert_eq!(odds.total_pool, 1000);
    assert_eq!(odds.yes_bps, 4000);
    assert_eq!(odds.no_bps, 6000);
    assert_eq!(ctx.client.get_payout_preview(&user1, &market_id), 500);

    // Verify token escrow balances
    assert_eq!(ctx.token.balance(&user1), 800);
    assert_eq!(ctx.token.balance(&user2), 800);
    assert_eq!(ctx.token.balance(&user3), 400);
    assert_eq!(ctx.token.balance(&ctx.contract_id), 1000);
    assert_eq!(ctx.client.get_escrow_balance(), 1000);

    let market = ctx.client.get_market(&market_id);
    assert_eq!(market.total_yes_amount, 400);
    assert_eq!(market.total_no_amount, 600);
    assert_eq!(market.outcome, Outcome::Pending);
    assert_eq!(market.token, ctx.token_id);

    // Fast forward past deadline and resolve to YES (1)
    ctx.env.ledger().set_timestamp(6000);
    ctx.client.resolve_market(&ctx.resolver, &market_id, &1);

    let resolved = ctx.client.get_market(&market_id);
    assert_eq!(resolved.outcome, Outcome::Yes);
    assert_eq!(resolved.resolved_at, 6000);

    // user1 and user2 each own 50% of YES pool -> each receives 500 from 1000 pool
    assert_eq!(ctx.client.get_payout_preview(&user3, &market_id), 0);
    let payout1 = ctx.client.claim_winnings(&user1, &market_id);
    assert_eq!(payout1, 500);
    assert_eq!(ctx.token.balance(&user1), 1300);
    assert_eq!(ctx.client.get_payout_preview(&user1, &market_id), 0);

    let payout2 = ctx.client.claim_winnings(&user2, &market_id);
    assert_eq!(payout2, 500);
    assert_eq!(ctx.token.balance(&user2), 1300);

    // Escrow fully drained after all winners claim
    assert_eq!(ctx.client.get_escrow_balance(), 0);

    // Double claim fails
    let double_claim = ctx.client.try_claim_winnings(&user1, &market_id);
    assert_eq!(double_claim, Err(Ok(Error::BetAlreadyClaimed)));

    // Losing bettor cannot claim
    let loser_claim = ctx.client.try_claim_winnings(&user3, &market_id);
    assert_eq!(loser_claim, Err(Ok(Error::NoWinningsToClaim)));
}

#[test]
fn test_invalid_market_refunds_all_bettors() {
    let ctx = setup_test();
    let user1 = Address::generate(&ctx.env);
    let user2 = Address::generate(&ctx.env);

    ctx.token_admin.mint(&user1, &500);
    ctx.token_admin.mint(&user2, &500);

    let market_id = ctx.client.create_market(
        &ctx.creator,
        &ctx.resolver,
        &String::from_str(&ctx.env, "Will Stellar Protocol 26 upgrade activate?"),
        &String::from_str(&ctx.env, "Invalidated for test verification"),
        &5000,
    );

    ctx.client.place_bet(&user1, &market_id, &1, &150);
    ctx.client.place_bet(&user2, &market_id, &2, &350);
    assert_eq!(ctx.client.get_escrow_balance(), 500);

    // Admin override resolves market as Invalid (3)
    ctx.client.resolve_market(&ctx.admin, &market_id, &3);

    assert_eq!(ctx.client.claim_winnings(&user1, &market_id), 150);
    assert_eq!(ctx.client.claim_winnings(&user2, &market_id), 350);
    assert_eq!(ctx.token.balance(&user1), 500);
    assert_eq!(ctx.token.balance(&user2), 500);
    assert_eq!(ctx.client.get_escrow_balance(), 0);
}

#[test]
fn test_pause_circuit_breaker_and_market_pagination() {
    let ctx = setup_test();
    let user1 = Address::generate(&ctx.env);
    ctx.token_admin.mint(&user1, &1000);

    let m1 = ctx.client.create_market(
        &ctx.creator,
        &ctx.resolver,
        &String::from_str(&ctx.env, "Stellar Market 1"),
        &String::from_str(&ctx.env, "Soroban DeFi TVL"),
        &5000,
    );
    let m2 = ctx.client.create_market(
        &ctx.creator,
        &ctx.resolver,
        &String::from_str(&ctx.env, "Stellar Market 2"),
        &String::from_str(&ctx.env, "Stellar Protocol Upgrade"),
        &6000,
    );
    let _m3 = ctx.client.create_market(
        &ctx.creator,
        &ctx.resolver,
        &String::from_str(&ctx.env, "Stellar Market 3"),
        &String::from_str(&ctx.env, "Stellar USDC Volume"),
        &7000,
    );

    // Paginated on-chain list_markets
    let page1 = ctx.client.list_markets(&1, &2);
    assert_eq!(page1.len(), 2);
    assert_eq!(page1.get(0).unwrap().id, m1);
    assert_eq!(page1.get(1).unwrap().id, m2);

    let page2 = ctx.client.list_markets(&3, &5);
    assert_eq!(page2.len(), 1);
    assert_eq!(page2.get(0).unwrap().id, 3);

    // Place bet before pause
    ctx.client.place_bet(&user1, &m1, &1, &250);

    // Pause contract: creating new markets and placing bets are blocked
    ctx.client.set_paused(&true);
    assert!(ctx.client.is_paused());

    assert_eq!(
        ctx.client.try_create_market(
            &ctx.creator,
            &ctx.resolver,
            &String::from_str(&ctx.env, "Blocked Market"),
            &String::from_str(&ctx.env, "desc"),
            &8000,
        ),
        Err(Ok(Error::ContractPaused))
    );
    assert_eq!(
        ctx.client.try_place_bet(&user1, &m1, &1, &100),
        Err(Ok(Error::ContractPaused))
    );

    // Resolution and user payout claims remain unblocked while paused (funds never trapped)
    ctx.client.resolve_market(&ctx.resolver, &m1, &1);
    assert_eq!(ctx.client.claim_winnings(&user1, &m1), 250);
    assert_eq!(ctx.token.balance(&user1), 1000);

    // Unpause restores betting
    ctx.client.set_paused(&false);
    ctx.client.place_bet(&user1, &m2, &2, &100);
    assert_eq!(ctx.client.get_escrow_balance(), 100);
}

#[test]
fn test_guards_and_error_conditions() {
    let ctx = setup_test();
    let user1 = Address::generate(&ctx.env);
    let outsider = Address::generate(&ctx.env);

    ctx.token_admin.mint(&user1, &1000);

    // Re-initialization fails
    assert_eq!(
        ctx.client.try_init(&ctx.admin, &ctx.token_id),
        Err(Ok(Error::AlreadyInitialized))
    );

    // Empty title fails
    assert_eq!(
        ctx.client.try_create_market(
            &ctx.creator,
            &ctx.resolver,
            &String::from_str(&ctx.env, ""),
            &String::from_str(&ctx.env, "desc"),
            &5000,
        ),
        Err(Ok(Error::EmptyTitle))
    );

    // Past deadline fails
    assert_eq!(
        ctx.client.try_create_market(
            &ctx.creator,
            &ctx.resolver,
            &String::from_str(&ctx.env, "Past Stellar Market"),
            &String::from_str(&ctx.env, "desc"),
            &999,
        ),
        Err(Ok(Error::MarketClosed))
    );

    let market_id = ctx.client.create_market(
        &ctx.creator,
        &ctx.resolver,
        &String::from_str(&ctx.env, "Valid Stellar Market"),
        &String::from_str(&ctx.env, "desc"),
        &5000,
    );

    // Zero/negative bet fails
    assert_eq!(
        ctx.client.try_place_bet(&user1, &market_id, &1, &0),
        Err(Ok(Error::InvalidAmount))
    );
    assert_eq!(
        ctx.client.try_place_bet(&user1, &market_id, &1, &-50),
        Err(Ok(Error::InvalidAmount))
    );

    // Invalid outcome fails
    assert_eq!(
        ctx.client.try_place_bet(&user1, &market_id, &3, &100),
        Err(Ok(Error::InvalidOutcome))
    );

    // Cross-betting fails
    ctx.client.place_bet(&user1, &market_id, &1, &100);
    assert_eq!(
        ctx.client.try_place_bet(&user1, &market_id, &2, &100),
        Err(Ok(Error::InvalidOutcome))
    );

    // Claiming before resolution fails
    assert_eq!(
        ctx.client.try_claim_winnings(&user1, &market_id),
        Err(Ok(Error::MarketNotResolved))
    );

    // Unauthorized resolver fails
    assert_eq!(
        ctx.client.try_resolve_market(&outsider, &market_id, &1),
        Err(Ok(Error::Unauthorized))
    );

    // Betting after deadline fails
    ctx.env.ledger().set_timestamp(5000);
    assert_eq!(
        ctx.client.try_place_bet(&user1, &market_id, &1, &50),
        Err(Ok(Error::MarketClosed))
    );

    // Resolving twice fails
    ctx.client.resolve_market(&ctx.resolver, &market_id, &1);
    assert_eq!(
        ctx.client.try_resolve_market(&ctx.resolver, &market_id, &2),
        Err(Ok(Error::MarketAlreadyResolved))
    );
}
