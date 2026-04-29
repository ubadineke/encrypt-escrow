use anchor_lang::prelude::*;
use encrypt_anchor::EncryptContext;
use encrypt_dsl::prelude::*;

declare_id!("4qAqqgpTCkbvcwZNTRFT9dB6o1HgEBmT8EAaeeGb5eeb");

#[program]
pub mod escrow_encrypt {
    use super::*;

    pub fn initialize_escrow(
        ctx: Context<InitializeEscrow>,
        escrow_id: [u8; 32],
        price_ct_id: [u8; 32],
        seller_balance_ct_id: [u8; 32],
    ) -> Result<()> {
        let escrow = &mut ctx.accounts.escrow;
        escrow.seller = ctx.accounts.seller.key();
        escrow.escrow_id = escrow_id;
        escrow.price_ct = price_ct_id;
        escrow.seller_balance_ct = seller_balance_ct_id;
        escrow.bump = ctx.bumps.escrow;
        // In a real app, transfer the physical NFT/Token to a vault PDA here
        Ok(())
    }

    pub fn deposit_and_execute(ctx: Context<ExecuteEscrow>, cpi_authority_bump: u8) -> Result<()> {
        let escrow = &mut ctx.accounts.escrow;
        escrow.buyer = ctx.accounts.buyer.key();
        escrow.buyer_balance_ct = ctx.accounts.buyer_balance_ct.key().to_bytes();
        escrow.success_flag_ct = ctx.accounts.success_flag_ct.key().to_bytes();

        let encrypt_ctx = EncryptContext {
            encrypt_program: ctx.accounts.encrypt_program.to_account_info(),
            config: ctx.accounts.config.to_account_info(),
            deposit: ctx.accounts.deposit.to_account_info(),
            cpi_authority: ctx.accounts.cpi_authority.to_account_info(),
            caller_program: ctx.accounts.caller_program.to_account_info(),
            network_encryption_key: ctx.accounts.network_encryption_key.to_account_info(),
            payer: ctx.accounts.buyer.to_account_info(),
            event_authority: ctx.accounts.event_authority.to_account_info(),
            system_program: ctx.accounts.system_program.to_account_info(),
            cpi_authority_bump,
        };

        // Graph execution via generated Encrypt Context
        encrypt_ctx.execute_escrow_graph(
            ctx.accounts.buyer_balance_ct.to_account_info(), // Input: Buyer Bal
            ctx.accounts.price_ct.to_account_info(),         // Input: Price
            ctx.accounts.seller_balance_ct.to_account_info(), // Input: Seller Bal
            ctx.accounts.buyer_balance_ct.to_account_info(), // Output: New Buyer Bal
            ctx.accounts.seller_balance_ct.to_account_info(), // Output: New Seller Bal
            ctx.accounts.success_flag_ct.to_account_info(),  // Output: Success (EBool)
        )?;

        Ok(())
    }

    /// 3. Request Decryption of the Success Flag
    pub fn request_decryption(
        ctx: Context<RequestDecryption>,
        cpi_authority_bump: u8,
    ) -> Result<()> {
        let encrypt_ctx = EncryptContext {
            encrypt_program: ctx.accounts.encrypt_program.to_account_info(),
            config: ctx.accounts.config.to_account_info(),
            deposit: ctx.accounts.deposit.to_account_info(),
            cpi_authority: ctx.accounts.cpi_authority.to_account_info(),
            caller_program: ctx.accounts.caller_program.to_account_info(),
            network_encryption_key: ctx.accounts.network_encryption_key.to_account_info(),
            payer: ctx.accounts.caller.to_account_info(),
            event_authority: ctx.accounts.event_authority.to_account_info(),
            system_program: ctx.accounts.system_program.to_account_info(),
            cpi_authority_bump,
        };

        let digest = encrypt_ctx.request_decryption(
            &ctx.accounts.request_acct.to_account_info(),
            &ctx.accounts.success_flag_ct.to_account_info(),
        )?;

        // Save the digest to verify against tampering later
        ctx.accounts.escrow.pending_digest = digest;
        Ok(())
    }

    /// 4. Finalize and Release Asset
    pub fn finalize_escrow(ctx: Context<FinalizeEscrow>) -> Result<()> {
        let escrow = &mut ctx.accounts.escrow;
        let expected_digest = &escrow.pending_digest;

        let req_data = ctx.accounts.request_acct.try_borrow_data()?;
        use encrypt_types::encrypted::Bool;

        let success =
            encrypt_anchor::accounts::read_decrypted_verified::<Bool>(&req_data, expected_digest)
                .map_err(|_| EscrowError::DecryptionNotComplete)?;

        escrow.result_revealed = true;
        escrow.is_successful = *success;

        // Example logic: Transfer SOL stored inside the Escrow PDA.
        // We will define an example 'amount'. Be sure to replace with your exact logic.
        let escrow_info = escrow.to_account_info();
        let amount = 1_000_000; // 0.001 SOL placeholder

        if *success {
            // Success: Transfer native SOL to the Buyer
            **escrow_info.try_borrow_mut_lamports()? -= amount;
            **ctx.accounts.buyer.try_borrow_mut_lamports()? += amount;
        } else {
            // Failure: Return native SOL to the Seller
            **escrow_info.try_borrow_mut_lamports()? -= amount;
            **ctx.accounts.seller.try_borrow_mut_lamports()? += amount;
        }

        Ok(())
    }
}

#[encrypt_fn]
fn execute_escrow_graph(
    buyer_balance: EUint64,
    escrow_price: EUint64,
    seller_balance: EUint64,
) -> (EUint64, EUint64, EBool) {
    let can_execute = buyer_balance >= escrow_price;

    let new_buyer_balance = if can_execute {
        buyer_balance - escrow_price
    } else {
        buyer_balance
    };

    let new_seller_balance = if can_execute {
        seller_balance + escrow_price
    } else {
        seller_balance
    };

    (new_buyer_balance, new_seller_balance, can_execute)
}

// Account Validation Structs
#[derive(Accounts)]
#[instruction(escrow_id: [u8; 32])]
pub struct InitializeEscrow<'info> {
    #[account(
        init,
        payer = seller,
        space = 8 + Escrow::INIT_SPACE,
        seeds = [b"escrow", escrow_id.as_ref()],
        bump
    )]
    pub escrow: Account<'info, Escrow>,
    #[account(mut)]
    pub seller: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ExecuteEscrow<'info> {
    #[account(mut)]
    pub escrow: Account<'info, Escrow>,
    #[account(mut)]
    pub buyer: Signer<'info>,

    // Ciphertext Accounts
    /// CHECK: Validated inside instruction
    pub price_ct: UncheckedAccount<'info>,
    /// CHECK: Validated inside instruction
    #[account(mut)]
    pub seller_balance_ct: UncheckedAccount<'info>,
    /// CHECK: Buyer's encrypted balance
    #[account(mut)]
    pub buyer_balance_ct: UncheckedAccount<'info>,
    /// CHECK: Output account for success flag
    #[account(mut)]
    pub success_flag_ct: UncheckedAccount<'info>,

    // Encrypt Protocol Boilerplate
    /// CHECK: Encrypt Program
    pub encrypt_program: UncheckedAccount<'info>,
    /// CHECK: Encrypt config
    pub config: UncheckedAccount<'info>,
    /// CHECK: Encrypt deposit
    #[account(mut)]
    pub deposit: UncheckedAccount<'info>,
    /// CHECK: CPI authority
    pub cpi_authority: UncheckedAccount<'info>,
    /// CHECK: Caller program
    pub caller_program: UncheckedAccount<'info>,
    /// CHECK: Network key
    pub network_encryption_key: UncheckedAccount<'info>,
    /// CHECK: Event authority
    pub event_authority: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RequestDecryption<'info> {
    #[account(mut)]
    pub escrow: Account<'info, Escrow>,
    #[account(mut)]
    pub caller: Signer<'info>,

    /// CHECK: The decryption request account (created by Encrypt program under the hood)
    #[account(mut)]
    pub request_acct: UncheckedAccount<'info>,
    /// CHECK: The FHE result flag we want to decrypt
    pub success_flag_ct: UncheckedAccount<'info>,

    // Encrypt Protocol Boilerplate (Same as ExecuteEscrow)
    /// CHECK: Encrypt Program
    pub encrypt_program: UncheckedAccount<'info>,
    /// CHECK: Encrypt config
    pub config: UncheckedAccount<'info>,
    /// CHECK: Encrypt deposit
    #[account(mut)]
    pub deposit: UncheckedAccount<'info>,
    /// CHECK: CPI authority
    pub cpi_authority: UncheckedAccount<'info>,
    /// CHECK: Caller program
    pub caller_program: UncheckedAccount<'info>,
    /// CHECK: Network key
    pub network_encryption_key: UncheckedAccount<'info>,
    /// CHECK: Event authority
    pub event_authority: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct FinalizeEscrow<'info> {
    #[account(mut)]
    pub escrow: Account<'info, Escrow>,

    /// CHECK: Completed decryption request account containing the plaintext boolean
    pub request_acct: UncheckedAccount<'info>,

    /// CHECK: Native SOL transfer destination if successful
    #[account(mut, address = escrow.buyer)]
    pub buyer: UncheckedAccount<'info>,

    /// CHECK: Native SOL return destination if failed
    #[account(mut, address = escrow.seller)]
    pub seller: UncheckedAccount<'info>,
}

//Accounts
#[account]
#[derive(InitSpace)]
pub struct Escrow {
    pub seller: Pubkey,
    pub buyer: Pubkey,
    pub escrow_id: [u8; 32],

    // Ciphertext Account Pubkeys
    pub price_ct: [u8; 32],
    pub seller_balance_ct: [u8; 32],
    pub buyer_balance_ct: [u8; 32],
    pub success_flag_ct: [u8; 32],

    // Decryption Tracking
    pub pending_digest: [u8; 32],
    pub result_revealed: bool,
    pub is_successful: bool,

    pub bump: u8,
}

#[error_code]
pub enum EscrowError {
    #[msg("The decryption process has not completed yet, or the digest signature does not match.")]
    DecryptionNotComplete,
}
