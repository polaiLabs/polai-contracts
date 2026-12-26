#![no_std]
#![allow(deprecated)]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, symbol_short, token, Address, BytesN, Env,
    String, Vec,
};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    MarketNotFound = 3,
    MarketClosed = 4,
    MarketAlreadyResolved = 5,
    MarketNotResolved = 6,
    InvalidOutcome = 7,
    InvalidAmount = 8,
    Unauthorized = 9,
    BetAlreadyClaimed = 10,
    NoWinningsToClaim = 11,
    Overflow = 12,
    EmptyTitle = 13,
    ContractPaused = 14,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[contracttype]
pub enum Outcome {
    Pending = 0,
    Yes = 1,
    No = 2,
    Invalid = 3,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[contracttype]
pub struct Market {
    pub id: u64,
    pub creator: Address,
    pub resolver: Address,
    pub token: Address,
    pub title: String,
    pub description: String,
    pub deadline: u64,
    pub total_yes_amount: i128,
    pub total_no_amount: i128,
    pub outcome: Outcome,
    pub resolved_at: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[contracttype]
pub struct MarketOdds {
    pub total_yes_amount: i128,
    pub total_no_amount: i128,
    pub total_pool: i128,
    pub yes_bps: u32,
    pub no_bps: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[contracttype]
pub struct Bet {
    pub user: Address,
    pub market_id: u64,
    pub outcome: Outcome,
    pub amount: i128,
    pub claimed: bool,
}

#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Admin,
    Token,
    Paused,
    MarketCounter,
    Market(u64),
    UserBet(Address, u64),
}

const STORAGE_TTL_THRESHOLD: u32 = 17280; // ~1 day in Stellar ledgers
const STORAGE_TTL_EXTEND: u32 = 518400; // ~30 days in Stellar ledgers
const MAX_LIST_LIMIT: u32 = 25;
const BPS_DENOMINATOR: i128 = 10_000;

#[contract]
pub struct PredictionMarketContract;

#[contractimpl]
impl PredictionMarketContract {
    /// Initialize the Polai Stellar prediction market contract with admin and SEP-41 / SAC token address
    pub fn init(env: Env, admin: Address, token: Address) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(Error::AlreadyInitialized);
        }
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage().instance().set(&DataKey::Paused, &false);
        env.storage().instance().set(&DataKey::MarketCounter, &0u64);
        env.storage()
            .instance()
            .extend_ttl(STORAGE_TTL_THRESHOLD, STORAGE_TTL_EXTEND);
        Ok(())
    }

    /// Upgrade contract WASM bytecode (admin only; standard Soroban upgradeability pattern)
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) -> Result<(), Error> {
        let admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(Error::NotInitialized)?;
        admin.require_auth();

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());
        env.storage()
            .instance()
            .extend_ttl(STORAGE_TTL_THRESHOLD, STORAGE_TTL_EXTEND);
        env.events()
            .publish((symbol_short!("upgraded"), admin), new_wasm_hash);
        Ok(())
    }

    /// Pause or unpause new market creation and betting (admin circuit breaker; claims remain open)
    pub fn set_paused(env: Env, paused: bool) -> Result<(), Error> {
        let admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(Error::NotInitialized)?;
        admin.require_auth();

        env.storage().instance().set(&DataKey::Paused, &paused);
        env.storage()
            .instance()
            .extend_ttl(STORAGE_TTL_THRESHOLD, STORAGE_TTL_EXTEND);
        env.events()
            .publish((symbol_short!("paused"), admin), paused);
        Ok(())
    }

    /// Create a new binary prediction market denominated in the protocol SEP-41 / SAC collateral token
    pub fn create_market(
        env: Env,
        creator: Address,
        resolver: Address,
        title: String,
        description: String,
        deadline: u64,
    ) -> Result<u64, Error> {
        let token: Address = env
            .storage()
            .instance()
            .get(&DataKey::Token)
            .ok_or(Error::NotInitialized)?;

        if env
            .storage()
            .instance()
            .get(&DataKey::Paused)
            .unwrap_or(false)
        {
            return Err(Error::ContractPaused);
        }

        creator.require_auth();

        if title.is_empty() {
            return Err(Error::EmptyTitle);
        }

        if deadline <= env.ledger().timestamp() {
            return Err(Error::MarketClosed);
        }

        let current_counter: u64 = env
            .storage()
            .instance()
            .get(&DataKey::MarketCounter)
            .unwrap_or(0u64);
        let counter = current_counter.checked_add(1).ok_or(Error::Overflow)?;

        let market = Market {
            id: counter,
            creator: creator.clone(),
            resolver: resolver.clone(),
            token,
            title: title.clone(),
            description: description.clone(),
            deadline,
            total_yes_amount: 0,
            total_no_amount: 0,
            outcome: Outcome::Pending,
            resolved_at: 0,
        };

        let market_key = DataKey::Market(counter);
        env.storage().persistent().set(&market_key, &market);
        env.storage().persistent().extend_ttl(
            &market_key,
            STORAGE_TTL_THRESHOLD,
            STORAGE_TTL_EXTEND,
        );
        env.storage()
            .instance()
            .set(&DataKey::MarketCounter, &counter);
        env.storage()
            .instance()
            .extend_ttl(STORAGE_TTL_THRESHOLD, STORAGE_TTL_EXTEND);

        env.events().publish(
            (symbol_short!("mkt_new"), counter),
            (creator, resolver, title, description, deadline),
        );

        Ok(counter)
    }

    /// Place a collateralized bet on an outcome (Yes = 1, No = 2) using the Stellar SAC token
    pub fn place_bet(
        env: Env,
        user: Address,
        market_id: u64,
        outcome_choice: u32,
        amount: i128,
    ) -> Result<(), Error> {
        if env
            .storage()
            .instance()
            .get(&DataKey::Paused)
            .unwrap_or(false)
        {
            return Err(Error::ContractPaused);
        }

        user.require_auth();

        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        let chosen_outcome = match outcome_choice {
            1 => Outcome::Yes,
            2 => Outcome::No,
            _ => return Err(Error::InvalidOutcome),
        };

        let market_key = DataKey::Market(market_id);
        let mut market: Market = env
            .storage()
            .persistent()
            .get(&market_key)
            .ok_or(Error::MarketNotFound)?;

        if env.ledger().timestamp() >= market.deadline {
            return Err(Error::MarketClosed);
        }

        if market.outcome != Outcome::Pending {
            return Err(Error::MarketAlreadyResolved);
        }

        let bet_key = DataKey::UserBet(user.clone(), market_id);
        let mut user_bet = env.storage().persistent().get(&bet_key).unwrap_or(Bet {
            user: user.clone(),
            market_id,
            outcome: chosen_outcome,
            amount: 0,
            claimed: false,
        });

        // Prevent cross-betting on both sides in the same parimutuel pool
        if user_bet.amount > 0 && user_bet.outcome != chosen_outcome {
            return Err(Error::InvalidOutcome);
        }

        user_bet.outcome = chosen_outcome;
        user_bet.amount = user_bet.amount.checked_add(amount).ok_or(Error::Overflow)?;

        match chosen_outcome {
            Outcome::Yes => {
                market.total_yes_amount = market
                    .total_yes_amount
                    .checked_add(amount)
                    .ok_or(Error::Overflow)?;
            }
            Outcome::No => {
                market.total_no_amount = market
                    .total_no_amount
                    .checked_add(amount)
                    .ok_or(Error::Overflow)?;
            }
            _ => return Err(Error::InvalidOutcome),
        }

        // Pull SEP-41 / SAC collateral tokens from user into contract escrow
        let contract_address = env.current_contract_address();
        let token_client = token::Client::new(&env, &market.token);
        token_client.transfer(&user, &contract_address, &amount);

        // Persist updated state and extend TTLs
        env.storage().persistent().set(&market_key, &market);
        env.storage().persistent().extend_ttl(
            &market_key,
            STORAGE_TTL_THRESHOLD,
            STORAGE_TTL_EXTEND,
        );
        env.storage().persistent().set(&bet_key, &user_bet);
        env.storage()
            .persistent()
            .extend_ttl(&bet_key, STORAGE_TTL_THRESHOLD, STORAGE_TTL_EXTEND);
        env.storage()
            .instance()
            .extend_ttl(STORAGE_TTL_THRESHOLD, STORAGE_TTL_EXTEND);

        env.events().publish(
            (symbol_short!("bet_new"), market_id, user),
            (outcome_choice, amount),
        );

        Ok(())
    }

    /// Resolve a market (market resolver or protocol admin authorization required)
    pub fn resolve_market(
        env: Env,
        caller: Address,
        market_id: u64,
        winning_outcome: u32,
    ) -> Result<(), Error> {
        caller.require_auth();

        let market_key = DataKey::Market(market_id);
        let mut market: Market = env
            .storage()
            .persistent()
            .get(&market_key)
            .ok_or(Error::MarketNotFound)?;

        if caller != market.resolver {
            let admin: Address = env
                .storage()
                .instance()
                .get(&DataKey::Admin)
                .ok_or(Error::NotInitialized)?;
            if caller != admin {
                return Err(Error::Unauthorized);
            }
        }

        if market.outcome != Outcome::Pending {
            return Err(Error::MarketAlreadyResolved);
        }

        market.outcome = match winning_outcome {
            1 => Outcome::Yes,
            2 => Outcome::No,
            3 => Outcome::Invalid,
            _ => return Err(Error::InvalidOutcome),
        };
        market.resolved_at = env.ledger().timestamp();

        env.storage().persistent().set(&market_key, &market);
        env.storage().persistent().extend_ttl(
            &market_key,
            STORAGE_TTL_THRESHOLD,
            STORAGE_TTL_EXTEND,
        );
        env.storage()
            .instance()
            .extend_ttl(STORAGE_TTL_THRESHOLD, STORAGE_TTL_EXTEND);

        env.events()
            .publish((symbol_short!("mkt_res"), market_id), winning_outcome);

        Ok(())
    }

    /// Claim escrowed parimutuel winnings (or full refund on Invalid outcome)
    pub fn claim_winnings(env: Env, user: Address, market_id: u64) -> Result<i128, Error> {
        user.require_auth();

        let market_key = DataKey::Market(market_id);
        let market: Market = env
            .storage()
            .persistent()
            .get(&market_key)
            .ok_or(Error::MarketNotFound)?;

        if market.outcome == Outcome::Pending {
            return Err(Error::MarketNotResolved);
        }

        let bet_key = DataKey::UserBet(user.clone(), market_id);
        let mut bet: Bet = env
            .storage()
            .persistent()
            .get(&bet_key)
            .ok_or(Error::NoWinningsToClaim)?;

        if bet.claimed {
            return Err(Error::BetAlreadyClaimed);
        }

        let payout = Self::calculate_payout(&market, &bet)?;

        if payout <= 0 {
            return Err(Error::NoWinningsToClaim);
        }

        // Checks-effects-interactions: mark claimed before releasing escrowed tokens
        bet.claimed = true;
        env.storage().persistent().set(&bet_key, &bet);
        env.storage()
            .persistent()
            .extend_ttl(&bet_key, STORAGE_TTL_THRESHOLD, STORAGE_TTL_EXTEND);
        env.storage()
            .instance()
            .extend_ttl(STORAGE_TTL_THRESHOLD, STORAGE_TTL_EXTEND);

        let contract_address = env.current_contract_address();
        let token_client = token::Client::new(&env, &market.token);
        token_client.transfer(&contract_address, &user, &payout);

        env.events()
            .publish((symbol_short!("mkt_clm"), market_id, user), payout);

        Ok(payout)
    }

    /// Read market details
    pub fn get_market(env: Env, market_id: u64) -> Result<Market, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Market(market_id))
            .ok_or(Error::MarketNotFound)
    }

    /// Read paginated markets directly from Soroban storage (capped at 25 per call)
    pub fn list_markets(env: Env, start_id: u64, limit: u32) -> Vec<Market> {
        let total = Self::get_market_count(env.clone());
        let mut results = Vec::new(&env);
        if total == 0 || limit == 0 {
            return results;
        }

        let capped_limit = if limit > MAX_LIST_LIMIT {
            MAX_LIST_LIMIT
        } else {
            limit
        };
        let first = if start_id == 0 { 1 } else { start_id };
        let mut id = first;
        let mut collected = 0u32;

        while id <= total && collected < capped_limit {
            if let Some(market) = env
                .storage()
                .persistent()
                .get::<DataKey, Market>(&DataKey::Market(id))
            {
                results.push_back(market);
                collected += 1;
            }
            id = match id.checked_add(1) {
                Some(next) => next,
                None => break,
            };
        }

        results
    }

    /// Compute implied parimutuel odds in basis points (0..=10000) for composable Soroban callers
    pub fn get_market_odds(env: Env, market_id: u64) -> Result<MarketOdds, Error> {
        let market: Market = env
            .storage()
            .persistent()
            .get(&DataKey::Market(market_id))
            .ok_or(Error::MarketNotFound)?;

        let total_pool = market
            .total_yes_amount
            .checked_add(market.total_no_amount)
            .ok_or(Error::Overflow)?;

        let (yes_bps, no_bps) = if total_pool <= 0 {
            (5_000u32, 5_000u32)
        } else {
            let yes_scaled = market
                .total_yes_amount
                .checked_mul(BPS_DENOMINATOR)
                .ok_or(Error::Overflow)?
                .checked_div(total_pool)
                .ok_or(Error::Overflow)?;
            let yb = yes_scaled as u32;
            (yb, 10_000u32.saturating_sub(yb))
        };

        Ok(MarketOdds {
            total_yes_amount: market.total_yes_amount,
            total_no_amount: market.total_no_amount,
            total_pool,
            yes_bps,
            no_bps,
        })
    }

    /// Preview a user's projected or settled payout without mutating state
    pub fn get_payout_preview(env: Env, user: Address, market_id: u64) -> Result<i128, Error> {
        let market: Market = env
            .storage()
            .persistent()
            .get(&DataKey::Market(market_id))
            .ok_or(Error::MarketNotFound)?;

        let bet: Bet = env
            .storage()
            .persistent()
            .get(&DataKey::UserBet(user, market_id))
            .ok_or(Error::NoWinningsToClaim)?;

        if market.outcome == Outcome::Pending {
            let total_pool = market
                .total_yes_amount
                .checked_add(market.total_no_amount)
                .ok_or(Error::Overflow)?;
            let side_pool = match bet.outcome {
                Outcome::Yes => market.total_yes_amount,
                Outcome::No => market.total_no_amount,
                _ => 0,
            };
            if side_pool <= 0 {
                return Ok(0);
            }
            return bet
                .amount
                .checked_mul(total_pool)
                .ok_or(Error::Overflow)?
                .checked_div(side_pool)
                .ok_or(Error::Overflow);
        }

        if bet.claimed {
            return Ok(0);
        }

        match Self::calculate_payout(&market, &bet) {
            Ok(p) => Ok(p),
            Err(Error::NoWinningsToClaim) => Ok(0),
            Err(e) => Err(e),
        }
    }

    /// Read user bet details
    pub fn get_bet(env: Env, user: Address, market_id: u64) -> Option<Bet> {
        env.storage()
            .persistent()
            .get(&DataKey::UserBet(user, market_id))
    }

    /// Read total number of created markets
    pub fn get_market_count(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::MarketCounter)
            .unwrap_or(0)
    }

    /// Read protocol admin address
    pub fn get_admin(env: Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(Error::NotInitialized)
    }

    /// Read protocol SEP-41 / SAC collateral token address
    pub fn get_token(env: Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Token)
            .ok_or(Error::NotInitialized)
    }

    /// Read emergency pause status
    pub fn is_paused(env: Env) -> bool {
        env.storage()
            .instance()
            .get(&DataKey::Paused)
            .unwrap_or(false)
    }

    /// Read current collateral balance held in escrow by this contract
    pub fn get_escrow_balance(env: Env) -> Result<i128, Error> {
        let token_address: Address = env
            .storage()
            .instance()
            .get(&DataKey::Token)
            .ok_or(Error::NotInitialized)?;
        let contract_address = env.current_contract_address();
        let token_client = token::Client::new(&env, &token_address);
        Ok(token_client.balance(&contract_address))
    }

    fn calculate_payout(market: &Market, bet: &Bet) -> Result<i128, Error> {
        let total_pool = market
            .total_yes_amount
            .checked_add(market.total_no_amount)
            .ok_or(Error::Overflow)?;

        if market.outcome == Outcome::Invalid {
            return Ok(bet.amount);
        }

        if bet.outcome != market.outcome {
            return Err(Error::NoWinningsToClaim);
        }

        let winning_pool = match market.outcome {
            Outcome::Yes => market.total_yes_amount,
            Outcome::No => market.total_no_amount,
            _ => 0,
        };

        if winning_pool <= 0 {
            return Err(Error::NoWinningsToClaim);
        }

        bet.amount
            .checked_mul(total_pool)
            .ok_or(Error::Overflow)?
            .checked_div(winning_pool)
            .ok_or(Error::NoWinningsToClaim)
    }
}

#[cfg(test)]
mod test;
