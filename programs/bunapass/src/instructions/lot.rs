use anchor_lang::prelude::*;

use crate::constants::{
    BPS_DENOMINATOR, MAX_PARENTS, MIN_MERGE_PARENTS, SEED_ACTOR, SEED_LOT, SEED_REGISTRY,
};
use crate::errors::BunaError;
use crate::events::{LotHarvested, LotMerged, LotProcessed, LotShipped, LotSplit, LotTransferred};
use crate::state::{Actor, Lot, LotStatus, Plot, Registry, Role, Stage};

fn new_lot(
    lot: &mut Account<Lot>,
    lot_id: [u8; 16],
    holder: Pubkey,
    stage: Stage,
    grams: u64,
    compliant: bool,
    source_plot: Pubkey,
    parents: Vec<Pubkey>,
    created_at: i64,
    bump: u8,
) {
    lot.lot_id = lot_id;
    lot.holder = holder;
    lot.stage = stage;
    lot.grams = grams;
    lot.compliant = compliant;
    lot.source_plot = source_plot;
    lot.parents = parents;
    lot.status = LotStatus::Active;
    lot.dds_hash = [0u8; 32];
    lot.created_at = created_at;
    lot.bump = bump;
}

// ---------------------------------------------------------------- harvest

#[derive(Accounts)]
#[instruction(lot_id: [u8; 16])]
pub struct Harvest<'info> {
    pub authority: Signer<'info>,
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(seeds = [SEED_REGISTRY], bump = registry.bump)]
    pub registry: Account<'info, Registry>,
    #[account(mut)]
    pub plot: Account<'info, Plot>,
    #[account(
        seeds = [SEED_ACTOR, authority.key().as_ref()],
        bump = actor.bump,
        constraint = actor.active @ BunaError::ActorInactive,
        constraint = actor.key() == plot.owner @ BunaError::Unauthorized
    )]
    pub actor: Account<'info, Actor>,
    #[account(
        init,
        payer = payer,
        space = 8 + Lot::INIT_SPACE,
        seeds = [SEED_LOT, lot_id.as_ref()],
        bump
    )]
    pub lot: Account<'info, Lot>,
    pub system_program: Program<'info, System>,
}

pub fn harvest(ctx: Context<Harvest>, lot_id: [u8; 16], grams: u64) -> Result<()> {
    require!(grams > 0, BunaError::ZeroAmount);
    let registry = &ctx.accounts.registry;
    let plot = &mut ctx.accounts.plot;
    require!(
        plot.status != crate::state::PlotStatus::Pending,
        BunaError::PlotNotAttested
    );

    // Season rollover before the cap check.
    if registry.season > plot.season {
        plot.harvested_g = 0;
        plot.season = registry.season;
    }

    // Yield cap: harvested <= area_ha * yield_cap (area is ha x100, so divide by 100).
    let cap = (plot.area_ha_x100 as u128)
        .checked_mul(registry.yield_cap_g_per_ha as u128)
        .ok_or(BunaError::MathOverflow)?
        / 100;
    let new_total = (plot.harvested_g as u128)
        .checked_add(grams as u128)
        .ok_or(BunaError::MathOverflow)?;
    require!(new_total <= cap, BunaError::YieldCapExceeded);
    plot.harvested_g = u64::try_from(new_total).map_err(|_| BunaError::MathOverflow)?;

    let compliant = plot.status == crate::state::PlotStatus::Compliant;
    let plot_key = plot.key();
    let holder = ctx.accounts.actor.key();
    let now = Clock::get()?.unix_timestamp;
    let lot_key = ctx.accounts.lot.key();
    new_lot(
        &mut ctx.accounts.lot,
        lot_id,
        holder,
        Stage::Cherry,
        grams,
        compliant,
        plot_key,
        Vec::new(),
        now,
        ctx.bumps.lot,
    );
    emit!(LotHarvested {
        lot: lot_key,
        plot: plot_key,
        grams,
        compliant,
    });
    Ok(())
}

// ---------------------------------------------------------------- transfer

#[derive(Accounts)]
pub struct TransferLot<'info> {
    pub authority: Signer<'info>,
    #[account(
        seeds = [SEED_ACTOR, authority.key().as_ref()],
        bump = actor.bump,
        constraint = actor.active @ BunaError::ActorInactive
    )]
    pub actor: Account<'info, Actor>,
    #[account(
        mut,
        constraint = lot.holder == actor.key() @ BunaError::Unauthorized
    )]
    pub lot: Account<'info, Lot>,
    pub recipient: Account<'info, Actor>,
}

pub fn transfer_lot(ctx: Context<TransferLot>) -> Result<()> {
    let lot = &mut ctx.accounts.lot;
    let recipient = &ctx.accounts.recipient;
    let from = &ctx.accounts.actor;
    require!(lot.status == LotStatus::Active, BunaError::LotNotActive);
    require!(recipient.active, BunaError::ActorInactive);
    let allowed = matches!(
        (from.role, recipient.role),
        (Role::Cooperative, Role::WashingStation)
            | (Role::Cooperative, Role::Exporter)
            | (Role::WashingStation, Role::Exporter)
    );
    require!(allowed, BunaError::InvalidTransfer);
    let lot_key = lot.key();
    let from_key = from.key();
    let to_key = recipient.key();
    lot.holder = to_key;
    emit!(LotTransferred {
        lot: lot_key,
        from: from_key,
        to: to_key,
    });
    Ok(())
}

// ---------------------------------------------------------------- split

#[derive(Accounts)]
#[instruction(child_a_id: [u8; 16], child_b_id: [u8; 16])]
pub struct SplitLot<'info> {
    pub authority: Signer<'info>,
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(
        seeds = [SEED_ACTOR, authority.key().as_ref()],
        bump = actor.bump,
        constraint = actor.active @ BunaError::ActorInactive
    )]
    pub actor: Account<'info, Actor>,
    #[account(
        mut,
        constraint = parent.holder == actor.key() @ BunaError::Unauthorized
    )]
    pub parent: Account<'info, Lot>,
    #[account(
        init,
        payer = payer,
        space = 8 + Lot::INIT_SPACE,
        seeds = [SEED_LOT, child_a_id.as_ref()],
        bump
    )]
    pub child_a: Account<'info, Lot>,
    #[account(
        init,
        payer = payer,
        space = 8 + Lot::INIT_SPACE,
        seeds = [SEED_LOT, child_b_id.as_ref()],
        bump
    )]
    pub child_b: Account<'info, Lot>,
    pub system_program: Program<'info, System>,
}

pub fn split_lot(
    ctx: Context<SplitLot>,
    child_a_id: [u8; 16],
    child_b_id: [u8; 16],
    grams_a: u64,
) -> Result<()> {
    let parent = &mut ctx.accounts.parent;
    require!(parent.status == LotStatus::Active, BunaError::LotNotActive);
    require!(
        grams_a > 0 && grams_a < parent.grams,
        BunaError::MassBalanceViolation
    );
    let grams_b = parent
        .grams
        .checked_sub(grams_a)
        .ok_or(BunaError::MathOverflow)?;

    let parent_key = parent.key();
    let holder = parent.holder;
    let stage = parent.stage;
    let compliant = parent.compliant;
    let source_plot = parent.source_plot;
    let now = Clock::get()?.unix_timestamp;
    parent.status = LotStatus::Consumed;

    let child_a_key = ctx.accounts.child_a.key();
    let child_b_key = ctx.accounts.child_b.key();
    new_lot(
        &mut ctx.accounts.child_a,
        child_a_id,
        holder,
        stage,
        grams_a,
        compliant,
        source_plot,
        vec![parent_key],
        now,
        ctx.bumps.child_a,
    );
    new_lot(
        &mut ctx.accounts.child_b,
        child_b_id,
        holder,
        stage,
        grams_b,
        compliant,
        source_plot,
        vec![parent_key],
        now,
        ctx.bumps.child_b,
    );

    emit!(LotSplit {
        parent: parent_key,
        child_a: child_a_key,
        child_b: child_b_key,
        grams_a,
        grams_b,
    });
    Ok(())
}

// ---------------------------------------------------------------- merge

#[derive(Accounts)]
#[instruction(child_id: [u8; 16])]
pub struct MergeLots<'info> {
    pub authority: Signer<'info>,
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(
        seeds = [SEED_ACTOR, authority.key().as_ref()],
        bump = actor.bump,
        constraint = actor.active @ BunaError::ActorInactive
    )]
    pub actor: Account<'info, Actor>,
    #[account(
        init,
        payer = payer,
        space = 8 + Lot::INIT_SPACE,
        seeds = [SEED_LOT, child_id.as_ref()],
        bump
    )]
    pub child: Account<'info, Lot>,
    pub system_program: Program<'info, System>,
}

pub fn merge_lots<'info>(ctx: Context<'info, MergeLots<'info>>, child_id: [u8; 16]) -> Result<()> {
    let parents = ctx.remaining_accounts;
    let n = parents.len();
    require!(
        (MIN_MERGE_PARENTS..=MAX_PARENTS).contains(&n),
        BunaError::InvalidParentCount
    );

    for i in 0..n {
        for j in (i + 1)..n {
            require_keys_neq!(
                parents[i].key(),
                parents[j].key(),
                BunaError::DuplicateParent
            );
        }
    }

    let actor_key = ctx.accounts.actor.key();
    let mut total: u64 = 0;
    let mut compliant = true;
    let mut stage: Option<Stage> = None;
    let mut keys: Vec<Pubkey> = Vec::with_capacity(n);

    for info in parents.iter() {
        require_keys_eq!(*info.owner, crate::ID, BunaError::InvalidLotAccount);
        require!(info.is_writable, BunaError::InvalidLotAccount);
        let lot =
            Account::<Lot>::try_from(info).map_err(|_| error!(BunaError::InvalidLotAccount))?;
        require!(lot.status == LotStatus::Active, BunaError::LotNotActive);
        require!(lot.holder == actor_key, BunaError::Unauthorized);
        match stage {
            None => stage = Some(lot.stage),
            Some(s) => require!(s == lot.stage, BunaError::StageMismatch),
        }
        total = total
            .checked_add(lot.grams)
            .ok_or(BunaError::MathOverflow)?;
        compliant = compliant && lot.compliant;
        keys.push(info.key());
    }
    let stage = stage.ok_or(BunaError::InvalidParentCount)?;
    let now = Clock::get()?.unix_timestamp;
    let child_key = ctx.accounts.child.key();

    new_lot(
        &mut ctx.accounts.child,
        child_id,
        actor_key,
        stage,
        total,
        compliant,
        Pubkey::default(),
        keys.clone(),
        now,
        ctx.bumps.child,
    );

    // Persist the parents as Consumed so they cannot be reused.
    for info in parents.iter() {
        let mut lot = Account::<Lot>::try_from(info)?;
        lot.status = LotStatus::Consumed;
        lot.exit(&crate::ID)?;
    }

    emit!(LotMerged {
        child: child_key,
        parents: keys,
        grams: total,
        compliant,
    });
    Ok(())
}

// ---------------------------------------------------------------- process

#[derive(Accounts)]
#[instruction(child_id: [u8; 16])]
pub struct ProcessLot<'info> {
    pub authority: Signer<'info>,
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(seeds = [SEED_REGISTRY], bump = registry.bump)]
    pub registry: Account<'info, Registry>,
    #[account(
        seeds = [SEED_ACTOR, authority.key().as_ref()],
        bump = actor.bump,
        constraint = actor.active @ BunaError::ActorInactive
    )]
    pub actor: Account<'info, Actor>,
    #[account(
        mut,
        constraint = parent.holder == actor.key() @ BunaError::Unauthorized
    )]
    pub parent: Account<'info, Lot>,
    #[account(
        init,
        payer = payer,
        space = 8 + Lot::INIT_SPACE,
        seeds = [SEED_LOT, child_id.as_ref()],
        bump
    )]
    pub child: Account<'info, Lot>,
    pub system_program: Program<'info, System>,
}

pub fn process_lot(ctx: Context<ProcessLot>, child_id: [u8; 16], out_grams: u64) -> Result<()> {
    let parent = &mut ctx.accounts.parent;
    require!(parent.status == LotStatus::Active, BunaError::LotNotActive);
    require!(out_grams > 0, BunaError::ZeroAmount);

    let role = ctx.accounts.actor.role;
    let registry = &ctx.accounts.registry;
    let (to_stage, ratio_bps) = match parent.stage {
        Stage::Cherry => {
            require!(role == Role::WashingStation, BunaError::InvalidRole);
            (Stage::Parchment, registry.ratio_cherry_to_parchment_bps)
        }
        Stage::Parchment => {
            require!(
                role == Role::WashingStation || role == Role::Exporter,
                BunaError::InvalidRole
            );
            (Stage::Green, registry.ratio_parchment_to_green_bps)
        }
        Stage::Green => return err!(BunaError::InvalidStage),
    };

    // Processing ratio: out * 10 000 <= in * ratio.
    let lhs = (out_grams as u128)
        .checked_mul(BPS_DENOMINATOR as u128)
        .ok_or(BunaError::MathOverflow)?;
    let rhs = (parent.grams as u128)
        .checked_mul(ratio_bps as u128)
        .ok_or(BunaError::MathOverflow)?;
    require!(lhs <= rhs, BunaError::RatioExceeded);

    let from_stage = parent.stage;
    let parent_key = parent.key();
    let in_grams = parent.grams;
    let compliant = parent.compliant;
    let source_plot = parent.source_plot;
    let holder = ctx.accounts.actor.key();
    let now = Clock::get()?.unix_timestamp;
    parent.status = LotStatus::Consumed;

    let child_key = ctx.accounts.child.key();
    new_lot(
        &mut ctx.accounts.child,
        child_id,
        holder,
        to_stage,
        out_grams,
        compliant,
        source_plot,
        vec![parent_key],
        now,
        ctx.bumps.child,
    );

    emit!(LotProcessed {
        parent: parent_key,
        child: child_key,
        from_stage,
        to_stage,
        in_grams,
        out_grams,
    });
    Ok(())
}

// ---------------------------------------------------------------- ship

#[derive(Accounts)]
pub struct ShipLot<'info> {
    pub authority: Signer<'info>,
    #[account(
        seeds = [SEED_ACTOR, authority.key().as_ref()],
        bump = actor.bump,
        constraint = actor.active @ BunaError::ActorInactive,
        constraint = actor.role == Role::Exporter @ BunaError::InvalidRole
    )]
    pub actor: Account<'info, Actor>,
    #[account(
        mut,
        constraint = lot.holder == actor.key() @ BunaError::Unauthorized
    )]
    pub lot: Account<'info, Lot>,
    pub importer: Account<'info, Actor>,
}

pub fn ship_lot(ctx: Context<ShipLot>, dds_hash: [u8; 32]) -> Result<()> {
    let lot = &mut ctx.accounts.lot;
    let importer = &ctx.accounts.importer;
    require!(lot.status == LotStatus::Active, BunaError::LotNotActive);
    require!(lot.stage == Stage::Green, BunaError::InvalidStage);
    require!(lot.compliant, BunaError::NotCompliant);
    require!(importer.role == Role::Importer, BunaError::InvalidRole);
    require!(importer.active, BunaError::ActorInactive);
    require!(dds_hash != [0u8; 32], BunaError::InvalidParameter);

    let lot_key = lot.key();
    let exporter = ctx.accounts.actor.key();
    let importer_key = importer.key();
    lot.dds_hash = dds_hash;
    lot.holder = importer_key;
    lot.status = LotStatus::Shipped;
    emit!(LotShipped {
        lot: lot_key,
        exporter,
        importer: importer_key,
        dds_hash,
    });
    Ok(())
}
