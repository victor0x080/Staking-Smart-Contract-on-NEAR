# ITLX Staking Smart Contract

A comprehensive Rust smart contract for the ITLX token staking reward system built on NEAR Protocol.

## Features

- **Flexible Staking**: Users can stake ITLX tokens with optional lock periods (90, 180, 365 days)
- **Dynamic APR**: Configurable base APR with lock period and NFT boosts
- **Reward Calculation**: Continuous accrual based on timestamps for precise rewards
- **Admin Controls**: Configurable parameters for APR, lock tiers, and NFT boosts
- **Security**: Reentrancy guard, panic handling, and state consistency checks
- **Gas Optimized**: Efficient storage and computation for minimal gas usage

## Contract Architecture

### Core Components

1. **StakingPosition**: Tracks user staking data including amount, timestamps, and rewards
2. **ContractConfig**: Manages APR settings, lock tiers, and NFT boost configurations
3. **BoostsHelper**: Interface for NFT and lock boost calculations
4. **ReentrancyGuard**: Prevents reentrancy attacks
5. **Admin Functions**: Secure parameter management

### APR Calculation

The APR is calculated using the formula:
```
APR = baseAprBps + lockBoostBps + (hasNFT ? nftBoostBps : 0)
```

Where:
- `baseAprBps`: Base APR in basis points (default: 1000 = 10%)
- `lockBoostBps`: Additional boost for lock periods (90d: +500bps, 180d: +1000bps, 365d: +2000bps)
- `nftBoostBps`: Additional boost for NFT holders (default: 1000 = +10%)

## Contract Functions

### User Functions

#### `stake(amount: U128, lock_days: Option<U64>)`
Stakes ITLX tokens with an optional lock period.

**Parameters:**
- `amount`: Amount of tokens to stake
- `lock_days`: Optional lock period in days (0 for no lock)

**Returns:** Promise for token transfer

#### `claim_staking_rewards()`
Claims accrued staking rewards.

**Returns:** Promise for reward transfer

#### `unstake()`
Withdraws staked tokens (only after lock period ends).

**Returns:** Promise for token return

### View Functions

#### `get_position(account_id: AccountId)`
Returns user's staking position details.

#### `calculate_pending_rewards(account_id: AccountId)`
Calculates pending rewards for a user.

#### `calculate_user_apr(account_id: AccountId)`
Calculates current APR for a user.

#### `get_config()`
Returns contract configuration.

#### `get_total_staked()`
Returns total staked amount across all users.

### Admin Functions

#### `set_base_apr(base_apr_bps: U128)`
Sets base APR in basis points (admin only).

#### `set_nft_boost(nft_boost_bps: U128)`
Sets NFT boost in basis points (admin only).

#### `set_lock_tier(days: u64, boost_bps: U128)`
Adds or updates a lock tier (admin only).

#### `remove_lock_tier(days: u64)`
Removes a lock tier (admin only).

#### `set_boosts_helper(boosts_helper: AccountId)`
Sets the boosts helper contract (admin only).

## Deployment

### Prerequisites

1. Install NEAR CLI:
```bash
npm install -g near-cli
```

2. Install Rust and NEAR SDK:
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cargo install cargo-near
```

### Build Contract

```bash
cd stakingsmartcontract
cargo near build
```

### Deploy to Testnet

1. Create a testnet account:
```bash
near create-account itlx-staking.testnet --masterAccount testnet
```

2. Deploy the contract:
```bash
near deploy --wasmFile target/wasm32-unknown-unknown/release/itlx_staking_contract.wasm --accountId itlx-staking.testnet
```

3. Initialize the contract:
```bash
near call itlx-staking.testnet new '{"token_account_id": "itlx-token.testnet"}' --accountId itlx-staking.testnet
```

### Deploy to Mainnet

1. Create a mainnet account:
```bash
near create-account itlx-staking.near --masterAccount near
```

2. Deploy the contract:
```bash
near deploy --wasmFile target/wasm32-unknown-unknown/release/itlx_staking_contract.wasm --accountId itlx-staking.near --networkId mainnet
```

3. Initialize the contract:
```bash
near call itlx-staking.near new '{"token_account_id": "itlx-token.near"}' --accountId itlx-staking.near --networkId mainnet
```

## Usage Examples

### Staking Tokens

```bash
# Stake 1000 ITLX tokens without lock
near call itlx-staking.testnet stake '{"amount": "1000000000000000000000000000", "lock_days": null}' --accountId user.testnet --gas 300000000000000

# Stake 1000 ITLX tokens with 90-day lock
near call itlx-staking.testnet stake '{"amount": "1000000000000000000000000000", "lock_days": {"Some": 90}}' --accountId user.testnet --gas 300000000000000
```

### Claiming Rewards

```bash
near call itlx-staking.testnet claim_staking_rewards '{}' --accountId user.testnet --gas 300000000000000
```

### Unstaking Tokens

```bash
near call itlx-staking.testnet unstake '{}' --accountId user.testnet --gas 300000000000000
```

### View Functions

```bash
# Get user position
near view itlx-staking.testnet get_position '{"account_id": "user.testnet"}'

# Get pending rewards
near view itlx-staking.testnet calculate_pending_rewards '{"account_id": "user.testnet"}'

# Get contract stats
near view itlx-staking.testnet get_contract_stats '{}'
```

### Admin Functions

```bash
# Set base APR to 15%
near call itlx-staking.testnet set_base_apr '{"base_apr_bps": "1500"}' --accountId itlx-staking.testnet

# Set NFT boost to 20%
near call itlx-staking.testnet set_nft_boost '{"nft_boost_bps": "2000"}' --accountId itlx-staking.testnet

# Add new lock tier (30 days, 2.5% boost)
near call itlx-staking.testnet set_lock_tier '{"days": 30, "boost_bps": "250"}' --accountId itlx-staking.testnet
```

## Testing

Run the test suite:

```bash
cargo test
```

The test suite includes:
- Contract initialization tests
- Configuration validation tests
- Admin function tests
- Security tests (reentrancy guard)
- APR calculation tests
- Lock tier management tests

## Security Considerations

1. **Reentrancy Protection**: All state-changing functions are protected by reentrancy guards
2. **Access Control**: Admin functions are restricted to contract owner
3. **Input Validation**: All inputs are validated for reasonable ranges
4. **Panic Handling**: Comprehensive error handling with descriptive messages
5. **State Consistency**: Internal state is validated for consistency

## Gas Optimization

The contract is optimized for gas efficiency:
- Efficient storage patterns using NEAR SDK collections
- Minimal state updates
- Optimized reward calculations
- Compressed release build configuration

## Integration with External Systems

The contract is designed to work with:
- **ITLX Token Contract**: For token transfers
- **BoostsHelper Contract**: For NFT and lock boost calculations
- **Supabase**: For off-chain points tracking (external integration)

## License

This project is licensed under the MIT License.

## Support

For questions or issues, please contact the ITLX development team.
