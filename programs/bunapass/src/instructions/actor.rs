use anchor_lang::prelude::*;

use crate::constants::{SEED_ACTOR, SEED_REGISTRY};
use crate::errors::BunaError;
use crate::events::{ActorRegistered, ActorStatusChanged};
use crate::state::{Actor, Registry, Role};

#[derive(Accounts)]
#[instruction(authority: Pubkey)]
pub struct RegisterActor<'info> {
    pub admin: Signer<'info>,
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(
        seeds = [SEED_REGISTRY],
        bump = registry.bump,
        has_one = admin @ BunaError::Unauthorized
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        init,
        payer = payer,
        space = 8 + Actor::INIT_SPACE,
        seeds = [SEED_ACTOR, authority.as_ref()],
        bump
    )]
    pub actor: Account<'info, Actor>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct SetActorActive<'info> {
    pub admin: Signer<'info>,
    #[account(
        seeds = [SEED_REGISTRY],
        bump = registry.bump,
        has_one = admin @ BunaError::Unauthorized
    )]
    pub registry: Account<'info, Registry>,
    #[account(mut)]
    pub actor: Account<'info, Actor>,
}

pub fn register_actor(
    ctx: Context<RegisterActor>,
    authority: Pubkey,
    role: Role,
    name_hash: [u8; 32],
) -> Result<()> {
    let actor_key = ctx.accounts.actor.key();
    let actor = &mut ctx.accounts.actor;
    actor.authority = authority;
    actor.role = role;
    actor.name_hash = name_hash;
    actor.active = true;
    actor.bump = ctx.bumps.actor;
    emit!(ActorRegistered {
        actor: actor_key,
        authority,
        role,
    });
    Ok(())
}

pub fn set_actor_active(ctx: Context<SetActorActive>, active: bool) -> Result<()> {
    let actor_key = ctx.accounts.actor.key();
    ctx.accounts.actor.active = active;
    emit!(ActorStatusChanged {
        actor: actor_key,
        active,
    });
    Ok(())
}
