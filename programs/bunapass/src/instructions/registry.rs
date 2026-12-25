use anchor_lang::prelude::*;

use crate::constants::{BPS_DENOMINATOR, SEED_REGISTRY};
use crate::errors::BunaError;
use crate::events::{RegistryInitialized, RegistryUpdated};
use crate::state::Registry;

fn validate_params(
    yield_cap_g_per_ha: u64,
    ratio_cherry_to_parchment_bps: u16,
    ratio_parchment_to_green_bps: u16,
) -> Result<()> {
    require!(yield_cap_g_per_ha > 0, BunaError::InvalidParameter);
    require!(
        (1..=BPS_DENOMINATOR as u16).contains(&ratio_cherry_to_parchment_bps),
        BunaError::InvalidParameter
    );
    require!(
        (1..=BPS_DENOMINATOR as u16).contains(&ratio_parchment_to_green_bps),
        BunaError::InvalidParameter
    );
    Ok(())
}

#[derive(Accounts)]
pub struct InitializeRegistry<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub admin: Signer<'info>,
    #[account(
        init,
        payer = payer,
        space = 8 + Registry::INIT_SPACE,
        seeds = [SEED_REGISTRY],
        bump
    )]
    pub registry: Account<'info, Registry>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UpdateRegistry<'info> {
    pub admin: Signer<'info>,
    #[account(
        mut,
        seeds = [SEED_REGISTRY],
        bump = registry.bump,
        has_one = admin @ BunaError::Unauthorized
    )]
    pub registry: Account<'info, Registry>,
}

pub fn initialize_registry(
    ctx: Context<InitializeRegistry>,
    verifier: Pubkey,
    sas_credential: Pubkey,
    plot_schema: Pubkey,
    yield_cap_g_per_ha: u64,
    ratio_cherry_to_parchment_bps: u16,
    ratio_parchment_to_green_bps: u16,
    season: u16,
) -> Result<()> {
    validate_params(
        yield_cap_g_per_ha,
        ratio_cherry_to_parchment_bps,
        ratio_parchment_to_green_bps,
    )?;
    let registry = &mut ctx.accounts.registry;
    registry.admin = ctx.accounts.admin.key();
    registry.verifier = verifier;
    registry.sas_credential = sas_credential;
    registry.plot_schema = plot_schema;
    registry.yield_cap_g_per_ha = yield_cap_g_per_ha;
    registry.ratio_cherry_to_parchment_bps = ratio_cherry_to_parchment_bps;
    registry.ratio_parchment_to_green_bps = ratio_parchment_to_green_bps;
    registry.season = season;
    registry.bump = ctx.bumps.registry;
    emit!(RegistryInitialized {
        admin: registry.admin,
        verifier,
    });
    Ok(())
}

pub fn update_registry(
    ctx: Context<UpdateRegistry>,
    verifier: Pubkey,
    sas_credential: Pubkey,
    plot_schema: Pubkey,
    yield_cap_g_per_ha: u64,
    ratio_cherry_to_parchment_bps: u16,
    ratio_parchment_to_green_bps: u16,
    season: u16,
) -> Result<()> {
    validate_params(
        yield_cap_g_per_ha,
        ratio_cherry_to_parchment_bps,
        ratio_parchment_to_green_bps,
    )?;
    let registry = &mut ctx.accounts.registry;
    registry.verifier = verifier;
    registry.sas_credential = sas_credential;
    registry.plot_schema = plot_schema;
    registry.yield_cap_g_per_ha = yield_cap_g_per_ha;
    registry.ratio_cherry_to_parchment_bps = ratio_cherry_to_parchment_bps;
    registry.ratio_parchment_to_green_bps = ratio_parchment_to_green_bps;
    registry.season = season;
    emit!(RegistryUpdated { season });
    Ok(())
}
