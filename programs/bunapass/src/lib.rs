//! BunaPass: EUDR compliance passports for Ethiopian coffee.
//!
//! A cooperative registers plots, a verifier records a SAS-attested verdict for each
//! one, and lots harvested from those plots are tracked from cherry to green bean.
//! See the README for the enforced rules and the known limits.

// Instruction arguments are positional in Anchor, so the registry handlers need many.
#![allow(clippy::too_many_arguments)]

use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod instructions;
pub mod sas;
pub mod state;

use instructions::*;
use state::{Region, Role, Verdict};

declare_id!("5Uoudbe1NDChJvCrZQhwinUuSn2iPYebKwX9o1Fph85q");

#[program]
pub mod bunapass {
    use super::*;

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
        instructions::registry::initialize_registry(
            ctx,
            verifier,
            sas_credential,
            plot_schema,
            yield_cap_g_per_ha,
            ratio_cherry_to_parchment_bps,
            ratio_parchment_to_green_bps,
            season,
        )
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
        instructions::registry::update_registry(
            ctx,
            verifier,
            sas_credential,
            plot_schema,
            yield_cap_g_per_ha,
            ratio_cherry_to_parchment_bps,
            ratio_parchment_to_green_bps,
            season,
        )
    }

    pub fn register_actor(
        ctx: Context<RegisterActor>,
        authority: Pubkey,
        role: Role,
        name_hash: [u8; 32],
    ) -> Result<()> {
        instructions::actor::register_actor(ctx, authority, role, name_hash)
    }

    pub fn set_actor_active(ctx: Context<SetActorActive>, active: bool) -> Result<()> {
        instructions::actor::set_actor_active(ctx, active)
    }

    pub fn register_plot(
        ctx: Context<RegisterPlot>,
        plot_id: [u8; 16],
        geometry_hash: [u8; 32],
        farmer_code_hash: [u8; 32],
        area_ha_x100: u32,
        region: Region,
    ) -> Result<()> {
        instructions::plot::register_plot(
            ctx,
            plot_id,
            geometry_hash,
            farmer_code_hash,
            area_ha_x100,
            region,
        )
    }

    pub fn attest_plot(ctx: Context<AttestPlot>, verdict: Verdict) -> Result<()> {
        instructions::plot::attest_plot(ctx, verdict)
    }

    pub fn harvest(ctx: Context<Harvest>, lot_id: [u8; 16], grams: u64) -> Result<()> {
        instructions::lot::harvest(ctx, lot_id, grams)
    }

    pub fn transfer_lot(ctx: Context<TransferLot>) -> Result<()> {
        instructions::lot::transfer_lot(ctx)
    }

    pub fn split_lot(
        ctx: Context<SplitLot>,
        child_a_id: [u8; 16],
        child_b_id: [u8; 16],
        grams_a: u64,
    ) -> Result<()> {
        instructions::lot::split_lot(ctx, child_a_id, child_b_id, grams_a)
    }

    pub fn merge_lots<'info>(
        ctx: Context<'info, MergeLots<'info>>,
        child_id: [u8; 16],
    ) -> Result<()> {
        instructions::lot::merge_lots(ctx, child_id)
    }

    pub fn process_lot(ctx: Context<ProcessLot>, child_id: [u8; 16], out_grams: u64) -> Result<()> {
        instructions::lot::process_lot(ctx, child_id, out_grams)
    }

    pub fn ship_lot(ctx: Context<ShipLot>, dds_hash: [u8; 32]) -> Result<()> {
        instructions::lot::ship_lot(ctx, dds_hash)
    }
}
