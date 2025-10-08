use near_sdk::test_utils::{accounts, VMContextBuilder};
use near_sdk::{testing_env, AccountId, Gas, VMContext};
use near_sdk::json_types::{U128, U64};

use crate::{ITLXStakingContract, ContractConfig, LockTier};

/// Helper function to create a VM context
fn get_context(predecessor_account_id: AccountId) -> VMContext {
    VMContextBuilder::new()
        .predecessor_account_id(predecessor_account_id)
        .attached_deposit(0)
        .account_balance(0)
        .build()
}

/// Helper function to create a VM context with attached deposit
fn get_context_with_deposit(predecessor_account_id: AccountId, deposit: u128) -> VMContext {
    VMContextBuilder::new()
        .predecessor_account_id(predecessor_account_id)
        .attached_deposit(deposit)
        .account_balance(0)
        .build()
}

/// Helper function to create a VM context with block timestamp
fn get_context_with_timestamp(predecessor_account_id: AccountId, timestamp: u64) -> VMContext {
    VMContextBuilder::new()
        .predecessor_account_id(predecessor_account_id)
        .attached_deposit(0)
        .account_balance(0)
        .block_timestamp(timestamp)
        .build()
}

#[test]
fn test_contract_initialization() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let contract = ITLXStakingContract::new(token_account_id.clone());
    
    assert_eq!(contract.token_account_id, token_account_id);
    assert_eq!(contract.total_staked, 0);
    assert_eq!(contract.total_rewards_distributed, 0);
    assert_eq!(contract.config.base_apr_bps, 1000); // 10%
    assert_eq!(contract.config.nft_boost_bps, 1000); // 10%
    assert_eq!(contract.config.lock_tiers.len(), 3);
}

#[test]
fn test_default_configuration() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let contract = ITLXStakingContract::new(token_account_id);
    let config = contract.get_config();
    
    assert_eq!(config.base_apr_bps, 1000); // 10%
    assert_eq!(config.nft_boost_bps, 1000); // 10%
    assert_eq!(config.lock_tiers.len(), 3);
    
    // Check lock tiers
    let tiers = config.lock_tiers;
    assert_eq!(tiers[0].days, 90);
    assert_eq!(tiers[0].boost_bps, 500); // 5%
    assert_eq!(tiers[1].days, 180);
    assert_eq!(tiers[1].boost_bps, 1000); // 10%
    assert_eq!(tiers[2].days, 365);
    assert_eq!(tiers[2].boost_bps, 2000); // 20%
}

#[test]
fn test_lock_tier_validation() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let contract = ITLXStakingContract::new(token_account_id);
    
    // Test valid lock periods
    assert!(contract.is_valid_lock_period(90));
    assert!(contract.is_valid_lock_period(180));
    assert!(contract.is_valid_lock_period(365));
    
    // Test invalid lock periods
    assert!(!contract.is_valid_lock_period(0));
    assert!(!contract.is_valid_lock_period(30));
    assert!(!contract.is_valid_lock_period(100));
}

#[test]
fn test_lock_boost_calculation() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let contract = ITLXStakingContract::new(token_account_id);
    
    // Test lock boost for different periods
    assert_eq!(contract.get_lock_boost_for_days(90), 500); // 5%
    assert_eq!(contract.get_lock_boost_for_days(180), 1000); // 10%
    assert_eq!(contract.get_lock_boost_for_days(365), 2000); // 20%
    assert_eq!(contract.get_lock_boost_for_days(0), 0); // No lock
    assert_eq!(contract.get_lock_boost_for_days(30), 0); // Invalid period
}

#[test]
fn test_apr_calculation() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let mut contract = ITLXStakingContract::new(token_account_id);
    
    let user = accounts(2);
    
    // Test APR without position
    let apr = contract.calculate_user_apr(user.clone());
    assert_eq!(apr, 1000); // Base APR only
    
    // Test APR with position (no lock, no NFT)
    // Note: This would require setting up a position, which needs the stake function
    // For now, we'll test the base case
}

#[test]
fn test_admin_functions() {
    let context = get_context(accounts(0)); // Contract owner
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let mut contract = ITLXStakingContract::new(token_account_id);
    
    // Test setting base APR
    contract.set_base_apr(U128(1500)); // 15%
    assert_eq!(contract.config.base_apr_bps, 1500);
    
    // Test setting NFT boost
    contract.set_nft_boost(U128(2000)); // 20%
    assert_eq!(contract.config.nft_boost_bps, 2000);
    
    // Test adding lock tier
    contract.set_lock_tier(30, U128(250)); // 30 days, 2.5% boost
    assert_eq!(contract.config.lock_tiers.len(), 4);
    
    // Test removing lock tier
    contract.remove_lock_tier(30);
    assert_eq!(contract.config.lock_tiers.len(), 3);
    
    // Test setting boosts helper
    let boosts_helper = accounts(3);
    contract.set_boosts_helper(boosts_helper.clone());
    assert_eq!(contract.boosts_helper, Some(boosts_helper));
    
    // Test removing boosts helper
    contract.remove_boosts_helper();
    assert_eq!(contract.boosts_helper, None);
}

#[test]
#[should_panic(expected = "Only admin can call this function")]
fn test_admin_functions_unauthorized() {
    let context = get_context(accounts(2)); // Non-admin user
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let mut contract = ITLXStakingContract::new(token_account_id);
    
    // This should panic because accounts(2) is not the admin
    contract.set_base_apr(U128(1500));
}

#[test]
fn test_reentrancy_guard() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let contract = ITLXStakingContract::new(token_account_id);
    
    // Test initial state
    assert!(!contract.reentrancy_guard.is_locked());
    
    // Test lock/unlock
    let mut guard = contract.reentrancy_guard.clone();
    guard.lock();
    assert!(guard.is_locked());
    
    guard.unlock();
    assert!(!guard.is_locked());
}

#[test]
#[should_panic(expected = "Reentrancy guard is already locked")]
fn test_reentrancy_guard_double_lock() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let contract = ITLXStakingContract::new(token_account_id);
    
    let mut guard = contract.reentrancy_guard.clone();
    guard.lock();
    guard.lock(); // This should panic
}

#[test]
#[should_panic(expected = "Reentrancy guard is not locked")]
fn test_reentrancy_guard_unlock_without_lock() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let contract = ITLXStakingContract::new(token_account_id);
    
    let mut guard = contract.reentrancy_guard.clone();
    guard.unlock(); // This should panic
}

#[test]
fn test_contract_stats() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let contract = ITLXStakingContract::new(token_account_id);
    
    let stats = contract.get_contract_stats();
    
    assert_eq!(stats.total_staked, 0);
    assert_eq!(stats.total_rewards_distributed, 0);
    assert_eq!(stats.total_positions, 0);
    assert_eq!(stats.base_apr_bps, 1000);
    assert_eq!(stats.nft_boost_bps, 1000);
    assert_eq!(stats.lock_tiers_count, 3);
}

#[test]
fn test_pending_rewards_calculation() {
    let context = get_context_with_timestamp(accounts(0), 1000000000000); // 1 second timestamp
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let contract = ITLXStakingContract::new(token_account_id);
    
    let user = accounts(2);
    
    // Test with no position
    let rewards = contract.calculate_pending_rewards(user);
    assert_eq!(rewards, 0);
}

#[test]
fn test_lock_tier_sorting() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let mut contract = ITLXStakingContract::new(token_account_id);
    
    // Add tiers in random order
    contract.set_lock_tier(30, U128(250));
    contract.set_lock_tier(60, U128(400));
    contract.set_lock_tier(120, U128(600));
    
    let tiers = contract.get_all_lock_tiers();
    
    // Verify they are sorted by days
    for i in 1..tiers.len() {
        assert!(tiers[i-1].days <= tiers[i].days);
    }
}

#[test]
fn test_configuration_validation() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let mut contract = ITLXStakingContract::new(token_account_id);
    
    // Test APR validation
    contract.set_base_apr(U128(10000)); // 100% - should be valid
    assert_eq!(contract.config.base_apr_bps, 10000);
    
    // Test NFT boost validation
    contract.set_nft_boost(U128(5000)); // 50% - should be valid
    assert_eq!(contract.config.nft_boost_bps, 5000);
}

#[test]
#[should_panic(expected = "APR cannot exceed 100%")]
fn test_apr_validation_exceeds_limit() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let mut contract = ITLXStakingContract::new(token_account_id);
    
    // This should panic because APR exceeds 100%
    contract.set_base_apr(U128(10001));
}

#[test]
#[should_panic(expected = "Lock boost cannot exceed 100%")]
fn test_lock_boost_validation_exceeds_limit() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let mut contract = ITLXStakingContract::new(token_account_id);
    
    // This should panic because lock boost exceeds 100%
    contract.set_lock_tier(90, U128(10001));
}

#[test]
#[should_panic(expected = "Lock days must be greater than 0")]
fn test_lock_tier_zero_days() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let mut contract = ITLXStakingContract::new(token_account_id);
    
    // This should panic because lock days is 0
    contract.set_lock_tier(0, U128(500));
}

#[test]
#[should_panic(expected = "Lock tier not found")]
fn test_remove_nonexistent_lock_tier() {
    let context = get_context(accounts(0));
    testing_env!(context);
    
    let token_account_id = accounts(1);
    let mut contract = ITLXStakingContract::new(token_account_id);
    
    // This should panic because lock tier doesn't exist
    contract.remove_lock_tier(999);
}
