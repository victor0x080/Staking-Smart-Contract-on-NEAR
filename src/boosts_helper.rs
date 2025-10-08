use near_sdk::borsh::{self, BorshDeserialize, BorshSerialize};
use near_sdk::{env, ext_contract, near_bindgen, AccountId, Gas, Promise, PromiseResult};

/// Gas for external calls
const GAS_FOR_BOOSTS_CALL: Gas = Gas::from_tgas(5);

/// External contract interface for BoostsHelper
#[ext_contract(ext_boosts_helper)]
trait BoostsHelperContract {
    /// Check if user has NFT
    fn has_nft(&self, account_id: AccountId) -> bool;
    
    /// Get NFT boost for user
    fn get_nft_boost(&self, account_id: AccountId) -> u128;
    
    /// Get lock boost for specific lock duration
    fn get_lock_boost(&self, lock_days: u64) -> u128;
}

/// BoostsHelper implementation
pub struct BoostsHelper;

impl BoostsHelper {
    /// Check if user has NFT (synchronous version for internal use)
    pub fn has_nft(account_id: AccountId, boosts_helper_contract: AccountId) -> bool {
        // This is a placeholder implementation
        // In a real scenario, you would make an external call to the BoostsHelper contract
        // For now, we'll return false as a default
        false
    }
    
    /// Get NFT boost for user (synchronous version for internal use)
    pub fn get_nft_boost(account_id: AccountId, boosts_helper_contract: AccountId) -> u128 {
        // This is a placeholder implementation
        // In a real scenario, you would make an external call to the BoostsHelper contract
        // For now, we'll return 0 as a default
        0
    }
    
    /// Get lock boost for specific lock duration (synchronous version for internal use)
    pub fn get_lock_boost(lock_days: u64, boosts_helper_contract: AccountId) -> u128 {
        // This is a placeholder implementation
        // In a real scenario, you would make an external call to the BoostsHelper contract
        // For now, we'll return 0 as a default
        0
    }
    
    /// Make external call to check if user has NFT
    pub fn check_nft_external(account_id: AccountId, boosts_helper_contract: AccountId) -> Promise {
        ext_boosts_helper::ext(boosts_helper_contract)
            .with_static_gas(GAS_FOR_BOOSTS_CALL)
            .has_nft(account_id)
    }
    
    /// Make external call to get NFT boost
    pub fn get_nft_boost_external(account_id: AccountId, boosts_helper_contract: AccountId) -> Promise {
        ext_boosts_helper::ext(boosts_helper_contract)
            .with_static_gas(GAS_FOR_BOOSTS_CALL)
            .get_nft_boost(account_id)
    }
    
    /// Make external call to get lock boost
    pub fn get_lock_boost_external(lock_days: u64, boosts_helper_contract: AccountId) -> Promise {
        ext_boosts_helper::ext(boosts_helper_contract)
            .with_static_gas(GAS_FOR_BOOSTS_CALL)
            .get_lock_boost(lock_days)
    }
}
