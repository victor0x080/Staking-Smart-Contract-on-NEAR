use near_sdk::borsh::{self, BorshDeserialize, BorshSerialize};
use near_sdk::collections::{LookupMap, UnorderedMap};
use near_sdk::json_types::{U128, U64};
use near_sdk::serde::{Deserialize, Serialize};
use near_sdk::{
    env, ext_contract, near_bindgen, require, AccountId, Gas, PanicOnDefault,
    Promise, PromiseResult, Timestamp, NearToken,
};
use schemars::JsonSchema;

mod boosts_helper;
mod security;

#[cfg(test)]
mod tests;

use boosts_helper::BoostsHelper;
use security::ReentrancyGuard;

/// Gas constants
const GAS_FOR_FT_TRANSFER: Gas = Gas::from_tgas(10);
const GAS_FOR_FT_TRANSFER_CALL: Gas = Gas::from_tgas(15);

/// Basis points (1% = 100 bps)
const BASIS_POINTS_DENOMINATOR: u128 = 10_000;

/// Default configuration values
const DEFAULT_BASE_APR_BPS: u128 = 1000; // 10%
const DEFAULT_NFT_BOOST_BPS: u128 = 1000; // 10%

/// Lock tier configuration
#[derive(BorshSerialize, BorshDeserialize, Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(crate = "near_sdk::serde")]
pub struct LockTier {
    pub days: u64,
    pub boost_bps: u128,
}

/// User staking position
#[derive(BorshSerialize, BorshDeserialize, Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(crate = "near_sdk::serde")]
pub struct StakingPosition {
    /// Amount of tokens staked
    pub amount: u128,
    /// Timestamp when staking started
    pub start_timestamp: Timestamp,
    /// Timestamp when position can be unstaked
    pub unlock_timestamp: Timestamp,
    /// Lock boost in basis points
    pub lock_boost_bps: u128,
    /// Reward debt for tracking accrued rewards
    pub reward_debt: u128,
    /// Last timestamp when rewards were updated
    pub last_updated: Timestamp,
}

/// Contract configuration
#[derive(BorshSerialize, BorshDeserialize, Serialize, Deserialize, Clone, Debug, JsonSchema)]
#[serde(crate = "near_sdk::serde")]
pub struct ContractConfig {
    /// Base APR in basis points
    pub base_apr_bps: u128,
    /// NFT boost in basis points
    pub nft_boost_bps: u128,
    /// Lock tiers with their respective boosts
    pub lock_tiers: Vec<LockTier>,
}

impl Default for ContractConfig {
    fn default() -> Self {
        Self {
            base_apr_bps: DEFAULT_BASE_APR_BPS,
            nft_boost_bps: DEFAULT_NFT_BOOST_BPS,
            lock_tiers: vec![
                LockTier {
                    days: 90,
                    boost_bps: 500, // 5%
                },
                LockTier {
                    days: 180,
                    boost_bps: 1000, // 10%
                },
                LockTier {
                    days: 365,
                    boost_bps: 2000, // 20%
                },
            ],
        }
    }
}

/// External contract interface for FT token
#[ext_contract(ext_ft)]
trait FungibleToken {
    fn ft_transfer(&mut self, receiver_id: AccountId, amount: U128, memo: Option<String>);
    fn ft_transfer_call(
        &mut self,
        receiver_id: AccountId,
        amount: U128,
        memo: Option<String>,
        msg: String,
    ) -> Promise;
    fn ft_balance_of(&self, account_id: AccountId) -> U128;
}

/// Main contract structure
#[near_bindgen]
#[derive(BorshDeserialize, BorshSerialize, PanicOnDefault)]
pub struct ITLXStakingContract {
    /// ITLX token contract account ID
    pub token_account_id: AccountId,
    /// Contract owner/admin
    pub owner_id: AccountId,
    /// Contract configuration
    pub config: ContractConfig,
    /// User staking positions
    pub positions: UnorderedMap<AccountId, StakingPosition>,
    /// Total staked amount
    pub total_staked: u128,
    /// Total rewards distributed
    pub total_rewards_distributed: u128,
    /// Boosts helper contract
    pub boosts_helper: Option<AccountId>,
    /// Reentrancy guard
    pub reentrancy_guard: ReentrancyGuard,
    /// Internally accounted FT balance recognized by the contract
    pub accounted_balance: u128,
}

/// Legacy contract state (before `accounted_balance` was added)
#[derive(BorshDeserialize, BorshSerialize)]
pub struct LegacyITLXStakingContract {
    pub token_account_id: AccountId,
    pub owner_id: AccountId,
    pub config: ContractConfig,
    pub positions: UnorderedMap<AccountId, StakingPosition>,
    pub total_staked: u128,
    pub total_rewards_distributed: u128,
    pub boosts_helper: Option<AccountId>,
    pub reentrancy_guard: ReentrancyGuard,
}

/// Contract initialization
#[near_bindgen]
impl ITLXStakingContract {
    /// Initialize the contract
    #[init]
    pub fn new(token_account_id: AccountId) -> Self {
        Self {
            token_account_id,
            owner_id: env::predecessor_account_id(),
            config: ContractConfig::default(),
            positions: UnorderedMap::new(b"p"),
            total_staked: 0,
            total_rewards_distributed: 0,
            boosts_helper: None,
            reentrancy_guard: ReentrancyGuard::new(),
            accounted_balance: 0,
        }
    }

    /// Migration to new state layout adding `accounted_balance`.
    /// Call once after deploying the new WASM over existing state.
    #[init(ignore_state)]
    pub fn migrate() -> Self {
        let old: LegacyITLXStakingContract = near_sdk::env::state_read()
            .expect("Old state not found");
        Self {
            token_account_id: old.token_account_id,
            owner_id: old.owner_id,
            config: old.config,
            positions: old.positions,
            total_staked: old.total_staked,
            total_rewards_distributed: old.total_rewards_distributed,
            boosts_helper: old.boosts_helper,
            reentrancy_guard: old.reentrancy_guard,
            accounted_balance: 0,
        }
    }

    /// Initialize the contract with owner (for migration)
    #[init]
    pub fn new_with_owner(token_account_id: AccountId, owner_id: AccountId) -> Self {
        Self {
            token_account_id,
            owner_id,
            config: ContractConfig::default(),
            positions: UnorderedMap::new(b"p"),
            total_staked: 0,
            total_rewards_distributed: 0,
            boosts_helper: None,
            reentrancy_guard: ReentrancyGuard::new(),
            accounted_balance: 0,
        }
    }

    /// Get contract configuration
    pub fn get_config(&self) -> ContractConfig {
        self.config.clone()
    }

    /// Get user staking position
    pub fn get_position(&self, account_id: AccountId) -> Option<StakingPosition> {
        self.positions.get(&account_id)
    }

    /// Get total staked amount
    pub fn get_total_staked(&self) -> U128 {
        U128(self.total_staked)
    }

    /// Get total rewards distributed
    pub fn get_total_rewards_distributed(&self) -> U128 {
        U128(self.total_rewards_distributed)
    }

    /// Get contract owner
    pub fn get_owner(&self) -> AccountId {
        self.owner_id.clone()
    }

    /// Get available lock tiers
    pub fn get_lock_tiers(&self) -> Vec<LockTier> {
        self.config.lock_tiers.clone()
    }

    /// Calculate current APR for a user
    pub fn calculate_user_apr(&self, account_id: AccountId) -> u128 {
        let mut apr = self.config.base_apr_bps;

        if let Some(position) = self.positions.get(&account_id) {
            apr += position.lock_boost_bps;

            // Add NFT boost if user has NFT
            if let Some(boosts_helper) = &self.boosts_helper {
                if BoostsHelper::has_nft(account_id, boosts_helper.clone()) {
                    apr += self.config.nft_boost_bps;
                }
            }
        }

        apr
    }

    /// Calculate pending rewards for a user
    pub fn calculate_pending_rewards(&self, account_id: AccountId) -> u128 {
        if let Some(position) = self.positions.get(&account_id) {
            let current_time = env::block_timestamp();
            let time_elapsed = current_time - position.last_updated;
            
            if time_elapsed == 0 {
                return 0;
            }

            let apr = self.calculate_user_apr(account_id);
            let annual_rewards = (position.amount * apr) / BASIS_POINTS_DENOMINATOR;
            let time_factor = time_elapsed as u128 / (365 * 24 * 60 * 60 * 1_000_000_000); // Convert to years
            
            annual_rewards * time_factor
        } else {
            0
        }
    }

    /// Stake tokens with optional lock period (expects tokens already transferred to this contract)
    /// This method reads the contract's FT balance and credits the stake if enough unaccounted
    /// tokens are present. Users should first transfer tokens to this contract, then call stake.
    pub fn stake(&mut self, amount: U128, lock_days: Option<U64>) -> Promise {
        require!(!self.reentrancy_guard.is_locked(), "Reentrancy guard is active");
        self.reentrancy_guard.lock();

        let amount_u128: u128 = amount.0;
        let lock_days_u64: u64 = lock_days.map(|d| d.0).unwrap_or(0);

        require!(amount_u128 > 0, "Amount must be greater than 0");
        require!(
            lock_days_u64 == 0 || self.is_valid_lock_period(lock_days_u64),
            "Invalid lock period"
        );

        let caller = env::predecessor_account_id();
        ext_ft::ext(self.token_account_id.clone())
            .with_static_gas(Gas::from_tgas(5))
            .ft_balance_of(env::current_account_id())
            .then(
                Self::ext(env::current_account_id())
                    .with_static_gas(Gas::from_tgas(10))
                    .on_stake_balance_checked(caller, amount, U64(lock_days_u64)),
            )
    }

    /// Finalize stake after checking external FT balance
    pub fn on_stake_balance_checked(
        &mut self,
        account_id: AccountId,
        amount: U128,
        lock_days: U64,
    ) -> String {
        let external_balance = match env::promise_result(0) {
            PromiseResult::Successful(value) => {
                if let Ok(bal) = near_sdk::serde_json::from_slice::<U128>(&value) {
                    bal.0
                } else {
                    self.reentrancy_guard.unlock();
                    env::panic_str("Failed to parse balance");
                }
            }
            _ => {
                self.reentrancy_guard.unlock();
                env::panic_str("Failed to fetch token balance");
            }
        };

        let requested = amount.0;
        require!(requested > 0, "Amount must be greater than 0");
        require!(external_balance >= self.accounted_balance, "Inconsistent contract balance");
        let unaccounted = external_balance - self.accounted_balance;
        require!(unaccounted >= requested, "Not enough transferred to staking contract");

        let current_time = env::block_timestamp();
        let lock_days_u64 = lock_days.0;
        require!(
            lock_days_u64 == 0 || self.is_valid_lock_period(lock_days_u64),
            "Invalid lock period"
        );
        let lock_boost_bps = if lock_days_u64 > 0 { self.get_lock_boost_for_days(lock_days_u64) } else { 0 };
        let unlock_timestamp = if lock_days_u64 > 0 {
            current_time + (lock_days_u64 * 24 * 60 * 60 * 1_000_000_000)
        } else {
            current_time
        };

        let mut position = self.positions.get(&account_id).unwrap_or(StakingPosition {
            amount: 0,
            start_timestamp: current_time,
            unlock_timestamp: current_time,
            lock_boost_bps: 0,
            reward_debt: 0,
            last_updated: current_time,
        });

        if position.amount > 0 {
            let pending_rewards = self.calculate_pending_rewards(account_id.clone());
            if pending_rewards > 0 { position.reward_debt += pending_rewards; }
        }

        position.amount += requested;
        position.last_updated = current_time;
        if lock_days_u64 > 0 && position.unlock_timestamp == position.start_timestamp {
            position.unlock_timestamp = unlock_timestamp;
            position.lock_boost_bps = lock_boost_bps;
        }

        self.positions.insert(&account_id, &position);
        self.total_staked += requested;
        self.accounted_balance += requested;

        self.reentrancy_guard.unlock();
        "Stake successful".to_string()
    }

    /// Credits a user's stake based on tokens already transferred to this contract
    /// via the FT. User should first send tokens to this contract, then call
    /// this method to attribute their deposit.
    pub fn sync_deposit(&mut self, amount: U128, lock_days: Option<U64>) -> Promise {
        require!(!self.reentrancy_guard.is_locked(), "Reentrancy guard is active");
        self.reentrancy_guard.lock();

        let caller = env::predecessor_account_id();
        ext_ft::ext(self.token_account_id.clone())
            .with_static_gas(Gas::from_tgas(5))
            .ft_balance_of(env::current_account_id())
            .then(
                Self::ext(env::current_account_id())
                    .with_static_gas(Gas::from_tgas(10))
                    .on_sync_deposit_callback(caller, amount, lock_days),
            )
    }

    /// Callback to finalize sync_deposit after reading external FT balance
    pub fn on_sync_deposit_callback(
        &mut self,
        account_id: AccountId,
        amount: U128,
        lock_days: Option<U64>,
    ) -> String {
        let external_balance = match env::promise_result(0) {
            PromiseResult::Successful(value) => {
                if let Ok(bal) = near_sdk::serde_json::from_slice::<U128>(&value) {
                    bal.0
                } else {
                    self.reentrancy_guard.unlock();
                    env::panic_str("Failed to parse balance");
                }
            }
            _ => {
                self.reentrancy_guard.unlock();
                env::panic_str("Failed to fetch token balance");
            }
        };

        let requested = amount.0;
        require!(requested > 0, "Amount must be greater than 0");

        // Ensure there are enough unaccounted tokens held by this contract
        require!(external_balance >= self.accounted_balance, "Inconsistent contract balance");
        let unaccounted = external_balance - self.accounted_balance;
        require!(unaccounted >= requested, "Not enough transferred to staking contract");

        let current_time = env::block_timestamp();
        let lock_days_u64: u64 = lock_days.map(|d| d.0).unwrap_or(0);
        require!(
            lock_days_u64 == 0 || self.is_valid_lock_period(lock_days_u64),
            "Invalid lock period"
        );
        let lock_boost_bps = if lock_days_u64 > 0 { self.get_lock_boost_for_days(lock_days_u64) } else { 0 };
        let unlock_timestamp = if lock_days_u64 > 0 {
            current_time + (lock_days_u64 * 24 * 60 * 60 * 1_000_000_000)
        } else {
            current_time
        };

        // Update or create position
        let mut position = self.positions.get(&account_id).unwrap_or(StakingPosition {
            amount: 0,
            start_timestamp: current_time,
            unlock_timestamp: current_time,
            lock_boost_bps: 0,
            reward_debt: 0,
            last_updated: current_time,
        });

        // Accrue pending rewards
        if position.amount > 0 {
            let pending_rewards = self.calculate_pending_rewards(account_id.clone());
            if pending_rewards > 0 { position.reward_debt += pending_rewards; }
        }

        position.amount += requested;
        position.last_updated = current_time;
        if lock_days_u64 > 0 && position.unlock_timestamp == position.start_timestamp {
            position.unlock_timestamp = unlock_timestamp;
            position.lock_boost_bps = lock_boost_bps;
        }

        self.positions.insert(&account_id, &position);
        self.total_staked += requested;
        self.accounted_balance += requested;

        self.reentrancy_guard.unlock();
        "Sync deposit successful".to_string()
    }

    /// Claim staking rewards
    pub fn claim_staking_rewards(&mut self) -> Promise {
        require!(!self.reentrancy_guard.is_locked(), "Reentrancy guard is active");
        self.reentrancy_guard.lock();

        let account_id = env::predecessor_account_id();
        let position = self.positions.get(&account_id);

        require!(position.is_some(), "No staking position found");
        let position = position.unwrap();

        require!(position.amount > 0, "No staked tokens");

        let pending_rewards = self.calculate_pending_rewards(account_id.clone());
        require!(pending_rewards > 0, "No rewards to claim");

        // Update position
        let mut updated_position = position.clone();
        updated_position.reward_debt += pending_rewards;
        updated_position.last_updated = env::block_timestamp();

        self.positions.insert(&account_id, &updated_position);
        self.total_rewards_distributed += pending_rewards;

        // Transfer rewards to user
        ext_ft::ext(self.token_account_id.clone())
            .with_static_gas(GAS_FOR_FT_TRANSFER)
            .with_attached_deposit(NearToken::from_yoctonear(1))
            .ft_transfer(account_id.clone(), U128(pending_rewards), Some("Staking rewards".to_string()))
            .then(
                Self::ext(env::current_account_id())
                    .with_static_gas(Gas::from_tgas(5))
                    .on_claim_callback(account_id, U128(pending_rewards)),
            )
    }

    /// Unstake tokens (only after lock period ends)
    pub fn unstake(&mut self) -> Promise {
        require!(!self.reentrancy_guard.is_locked(), "Reentrancy guard is active");
        self.reentrancy_guard.lock();

        let account_id = env::predecessor_account_id();
        let position = self.positions.get(&account_id);

        require!(position.is_some(), "No staking position found");
        let position = position.unwrap();

        require!(position.amount > 0, "No staked tokens");
        require!(
            env::block_timestamp() >= position.unlock_timestamp,
            "Tokens are still locked"
        );

        // Claim any pending rewards first
        let pending_rewards = self.calculate_pending_rewards(account_id.clone());
        let total_amount = position.amount + pending_rewards;

        // Remove position
        self.positions.remove(&account_id);
        self.total_staked -= position.amount;
        self.total_rewards_distributed += pending_rewards;

        // Transfer tokens back to user
        ext_ft::ext(self.token_account_id.clone())
            .with_static_gas(GAS_FOR_FT_TRANSFER)
            .with_attached_deposit(NearToken::from_yoctonear(1))
            .ft_transfer(
                account_id.clone(),
                U128(total_amount),
                Some("Unstaking".to_string()),
            )
            .then(
                Self::ext(env::current_account_id())
                    .with_static_gas(Gas::from_tgas(5))
                    .on_unstake_callback(account_id, U128(total_amount)),
            )
    }

    /// Check if lock period is valid
    fn is_valid_lock_period(&self, lock_days: u64) -> bool {
        self.config.lock_tiers.iter().any(|tier| tier.days == lock_days)
    }

    /// Get lock boost for specific number of days
    fn get_lock_boost_for_days(&self, lock_days: u64) -> u128 {
        self.config
            .lock_tiers
            .iter()
            .find(|tier| tier.days == lock_days)
            .map(|tier| tier.boost_bps)
            .unwrap_or(0)
    }

    /// Callback for stake operation
    pub fn on_stake_callback(
        &mut self,
        account_id: AccountId,
        amount: U128,
        lock_days: U64,
    ) -> String {
        match env::promise_result(0) {
            PromiseResult::Successful(_) => {
                self.reentrancy_guard.unlock();
                env::log_str(&format!(
                    "Successfully staked {} tokens for {} days for user {}",
                    amount.0,
                    lock_days.0,
                    account_id
                ));
                "Stake successful".to_string()
            }
            PromiseResult::Failed => {
                self.reentrancy_guard.unlock();
                env::panic_str("Failed to transfer tokens for staking");
            }
        }
    }

    /// Callback for claim operation
    pub fn on_claim_callback(&mut self, account_id: AccountId, amount: U128) -> String {
        match env::promise_result(0) {
            PromiseResult::Successful(_) => {
                self.reentrancy_guard.unlock();
                env::log_str(&format!(
                    "Successfully claimed {} rewards for user {}",
                    amount.0,
                    account_id
                ));
                "Claim successful".to_string()
            }
            PromiseResult::Failed => {
                self.reentrancy_guard.unlock();
                env::panic_str("Failed to transfer rewards");
            }
        }
    }

    /// Callback for unstake operation
    pub fn on_unstake_callback(&mut self, account_id: AccountId, amount: U128) -> String {
        match env::promise_result(0) {
            PromiseResult::Successful(_) => {
                self.reentrancy_guard.unlock();
                env::log_str(&format!(
                    "Successfully unstaked {} tokens for user {}",
                    amount.0,
                    account_id
                ));
                "Unstake successful".to_string()
            }
            PromiseResult::Failed => {
                self.reentrancy_guard.unlock();
                env::panic_str("Failed to transfer tokens for unstaking");
            }
        }
    }

    /// Set base APR in basis points (admin only)
    pub fn set_base_apr(&mut self, base_apr_bps: U128) {
        self.assert_admin();
        require!(base_apr_bps.0 <= 10000, "APR cannot exceed 100%");
        
        self.config.base_apr_bps = base_apr_bps.0;
        env::log_str(&format!("Base APR set to {} bps", base_apr_bps.0));
    }

    /// Set NFT boost in basis points (admin only)
    pub fn set_nft_boost(&mut self, nft_boost_bps: U128) {
        self.assert_admin();
        require!(nft_boost_bps.0 <= 10000, "NFT boost cannot exceed 100%");
        
        self.config.nft_boost_bps = nft_boost_bps.0;
        env::log_str(&format!("NFT boost set to {} bps", nft_boost_bps.0));
    }

    /// Add or update a lock tier (admin only)
    pub fn set_lock_tier(&mut self, days: u64, boost_bps: U128) {
        self.assert_admin();
        require!(days > 0, "Lock days must be greater than 0");
        require!(boost_bps.0 <= 10000, "Lock boost cannot exceed 100%");
        
        // Remove existing tier with same days if it exists
        self.config.lock_tiers.retain(|tier| tier.days != days);
        
        // Add new tier
        self.config.lock_tiers.push(LockTier {
            days,
            boost_bps: boost_bps.0,
        });
        
        // Sort tiers by days
        self.config.lock_tiers.sort_by(|a, b| a.days.cmp(&b.days));
        
        env::log_str(&format!("Lock tier set: {} days, {} bps boost", days, boost_bps.0));
    }

    /// Remove a lock tier (admin only)
    pub fn remove_lock_tier(&mut self, days: u64) {
        self.assert_admin();
        
        let initial_length = self.config.lock_tiers.len();
        self.config.lock_tiers.retain(|tier| tier.days != days);
        
        require!(
            self.config.lock_tiers.len() < initial_length,
            "Lock tier not found"
        );
        
        env::log_str(&format!("Lock tier removed: {} days", days));
    }

    /// Set boosts helper contract (admin only)
    pub fn set_boosts_helper(&mut self, boosts_helper: AccountId) {
        self.assert_admin();
        
        self.boosts_helper = Some(boosts_helper.clone());
        env::log_str(&format!("Boosts helper set to {}", boosts_helper));
    }

    /// Remove boosts helper contract (admin only)
    pub fn remove_boosts_helper(&mut self) {
        self.assert_admin();
        
        self.boosts_helper = None;
        env::log_str("Boosts helper removed");
    }

    /// Assert that the caller is an admin
    fn assert_admin(&self) {
        require!(
            env::predecessor_account_id() == self.owner_id,
            "Only admin can call this function"
        );
    }

    /// View: check if reentrancy guard is locked
    pub fn is_guard_locked(&self) -> bool {
        self.reentrancy_guard.is_locked()
    }

    /// Admin-only: force unlock the reentrancy guard in case it was left locked by a failed call
    pub fn force_unlock_guard(&mut self) {
        self.assert_admin();
        self.reentrancy_guard.unlock();
    }
}
