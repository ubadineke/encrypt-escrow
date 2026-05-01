# Escrow Encrypt

> **Note:** This is an example repository for videos in a Privacy Series.
> - [Writing FHE Programs](https://youtu.be/_lxbHnVXiwE?si=oNC_DhOhFP1K31BU)
> - [Testing FHE Programs with Litesvm](https://youtu.be/uESUBGi2DV8?si=kM9AyxrHU79MXdSH)

A Solana Anchor program demonstrating atomic escrow with Fully Homomorphic Encryption (FHE). This example shows how to use encrypted state to facilitate trustless asset swaps where the success condition is determined by encrypted balance comparisons.

## Overview

The `escrow-encrypt` program enables:
- **Encrypted State Management**: Buyer and seller balances remain encrypted throughout the transaction
- **FHE Computation**: The escrow logic executes over encrypted data without decrypting intermediate values
- **Atomic Settlement**: Assets only transfer after decrypted verification confirms the trade conditions were met

## Program Instructions

### 1. `initialize_escrow`
Sets up an escrow agreement with a specific price and encrypted balance accounts.

**Parameters:**
- `escrow_id`: Unique identifier for this escrow
- `price_ct_id`: Encrypted price amount
- `seller_balance_ct_id`: Seller's encrypted balance

**Accounts:**
- `escrow`: Derived PDA for escrow state
- `seller`: Signer (escrow creator)

### 2. `deposit_and_execute`
Buyer deposits and the encrypted swap logic executes over FHE state.

**Computes (encrypted):**
- Check if `buyer_balance >= escrow_price`
- Update buyer and seller balances
- Set success flag based on comparison result

**Accounts:**
- `escrow`: PDA state
- `buyer`: Signer (initiates transaction)
- Encrypted account inputs/outputs
- Encrypt protocol accounts

### 3. `request_decryption`
Request decryption of the success flag to determine settlement direction.

**Parameters:**
- `cpi_authority_bump`: PDA bump for CPI authority

**Accounts:**
- `request_acct`: Decryption request (written by Encrypt program)
- `success_flag_ct`: Encrypted boolean result

### 4. `finalize_escrow`
Settles the escrow by transferring SOL based on the decrypted success flag.

**Logic:**
- If successful: Transfer SOL to buyer
- If failed: Return SOL to seller

**Accounts:**
- `request_acct`: Contains decrypted result
- `buyer` / `seller`: SOL transfer destinations

## Escrow State

```rust
pub struct Escrow {
    pub seller: Pubkey,
    pub buyer: Pubkey,
    pub escrow_id: [u8; 32],
    pub price_ct: [u8; 32],                 // Encrypted price
    pub seller_balance_ct: [u8; 32],        // Encrypted seller balance
    pub buyer_balance_ct: [u8; 32],         // Encrypted buyer balance
    pub success_flag_ct: [u8; 32],          // Encrypted success flag
    pub pending_digest: [u8; 32],           // Decryption verification
    pub result_revealed: bool,
    pub is_successful: bool,
    pub bump: u8,
}
```

## Build & Test

### Build
```bash
cargo build-sbf
```

### Test
```bash
cargo test --test litesvm
```

## Example Flow

1. **Initialize**: Seller creates escrow with `price = 10`, `seller_balance = 100` (encrypted)
2. **Execute**: Buyer deposits with `buyer_balance = 50` (encrypted)
   - FHE logic: `success = (50 >= 10)` → **true**
   - Balances updated: `seller_balance = 110`, `buyer_balance = 40`
3. **Request Decryption**: Request decryption of success flag
4. **Finalize**: Escrow either:
   - Transfers 0.001 SOL to buyer (success=true)
   - Transfers 0.001 SOL to seller (success=false)

## Key Concepts

- **FHE Over CPI**: The encrypted computation is delegated to the Encrypt program via CPI
- **Signer Privilege**: The request account must be a signer to authorize decryption requests
- **Digest Verification**: Ensures decrypted values haven't been tampered with between request and finalization

<!-- ## Integration

This program uses the shared Anchor SDK wrapper (`encrypt_anchor`) for FHE CPI operations. See [encrypt-anchor documentation](../../program-sdk/anchor/) for implementation details. -->
