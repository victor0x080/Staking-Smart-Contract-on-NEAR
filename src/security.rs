use near_sdk::borsh::{self, BorshDeserialize, BorshSerialize};
use near_sdk::{env, near_bindgen, require};

/// Reentrancy guard implementation
#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, Default)]
pub struct ReentrancyGuard {
    /// Flag indicating if the guard is currently locked
    locked: bool,
}

impl ReentrancyGuard {
    /// Create a new reentrancy guard
    pub fn new() -> Self {
        Self { locked: false }
    }

    /// Lock the guard to prevent reentrancy
    pub fn lock(&mut self) {
        require!(!self.locked, "Reentrancy guard is already locked");
        self.locked = true;
    }

    /// Unlock the guard
    pub fn unlock(&mut self) {
        require!(self.locked, "Reentrancy guard is not locked");
        self.locked = false;
    }

    /// Check if the guard is locked
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Assert that the guard is not locked
    pub fn assert_not_locked(&self) {
        require!(!self.locked, "Reentrancy guard is locked");
    }
}
