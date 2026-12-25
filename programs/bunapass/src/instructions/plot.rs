use anchor_lang::prelude::*;

use crate::constants::{MAX_AREA_HA_X100, SEED_ACTOR, SEED_PLOT, SEED_REGISTRY};
use crate::errors::BunaError;
use crate::events::{PlotAttested, PlotRegistered};
use crate::sas::validate_attestation;
use crate::state::{Actor, Plot, PlotStatus, Region, Registry, Role, Verdict};

#[derive(Accounts)]
#[instruction(plot_id: [u8; 16])]
pub struct RegisterPlot<'info> {
    pub authority: Signer<'info>,
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(
        seeds = [SEED_REGISTRY],
        bump = registry.bump
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        seeds = [SEED_ACTOR, authority.key().as_ref()],
        bump = actor.bump,
        constraint = actor.active @ BunaError::ActorInactive,
        constraint = actor.role == Role::Cooperative @ BunaError::InvalidRole
    )]
    pub actor: Account<'info, Actor>,
    #[account(
        init,
        payer = payer,
        space = 8 + Plot::INIT_SPACE,
        seeds = [SEED_PLOT, plot_id.as_ref()],
        bump
    )]
    pub plot: Account<'info, Plot>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct AttestPlot<'info> {
    pub verifier: Signer<'info>,
    #[account(
        seeds = [SEED_REGISTRY],
        bump = registry.bump,
        has_one = verifier @ BunaError::Unauthorized
    )]
    pub registry: Account<'info, Registry>,
    #[account(mut)]
    pub plot: Account<'info, Plot>,
    /// CHECK: owner, PDA address, contents and expiry are validated in `sas::validate_attestation`.
    pub attestation: UncheckedAccount<'info>,
}

pub fn register_plot(
    ctx: Context<RegisterPlot>,
    plot_id: [u8; 16],
    geometry_hash: [u8; 32],
    farmer_code_hash: [u8; 32],
    area_ha_x100: u32,
    region: Region,
) -> Result<()> {
    require!(
        (1..=MAX_AREA_HA_X100).contains(&area_ha_x100),
        BunaError::InvalidArea
    );
    require!(geometry_hash != [0u8; 32], BunaError::InvalidParameter);

    let plot_key = ctx.accounts.plot.key();
    let registry_season = ctx.accounts.registry.season;
    let owner = ctx.accounts.actor.key();
    let now = Clock::get()?.unix_timestamp;
    let plot = &mut ctx.accounts.plot;
    plot.plot_id = plot_id;
    plot.owner = owner;
    plot.geometry_hash = geometry_hash;
    plot.farmer_code_hash = farmer_code_hash;
    plot.area_ha_x100 = area_ha_x100;
    plot.region = region;
    plot.status = PlotStatus::Pending;
    plot.verdict = Verdict::None;
    plot.attestation = Pubkey::default();
    plot.season = registry_season;
    plot.harvested_g = 0;
    plot.created_at = now;
    plot.bump = ctx.bumps.plot;
    emit!(PlotRegistered {
        plot: plot_key,
        owner,
        area_ha_x100,
        region,
    });
    Ok(())
}

pub fn attest_plot(ctx: Context<AttestPlot>, verdict: Verdict) -> Result<()> {
    let plot_key = ctx.accounts.plot.key();
    let attestation_info = ctx.accounts.attestation.to_account_info();
    validate_attestation(
        &attestation_info,
        &ctx.accounts.registry,
        &ctx.accounts.plot,
        plot_key,
        verdict,
    )?;

    let attestation_key = attestation_info.key();
    let plot = &mut ctx.accounts.plot;
    plot.verdict = verdict;
    plot.status = match verdict {
        Verdict::Low | Verdict::ReviewedCompliant => PlotStatus::Compliant,
        Verdict::High | Verdict::ReviewedNonCompliant => PlotStatus::NonCompliant,
        Verdict::None => return err!(BunaError::InvalidParameter),
    };
    plot.attestation = attestation_key;
    emit!(PlotAttested {
        plot: plot_key,
        verdict,
        attestation: attestation_key,
    });
    Ok(())
}
