use anchor_lang::prelude::*;

use crate::state::{Region, Role, Stage, Verdict};

#[event]
pub struct RegistryInitialized {
    pub admin: Pubkey,
    pub verifier: Pubkey,
}

#[event]
pub struct RegistryUpdated {
    pub season: u16,
}

#[event]
pub struct ActorRegistered {
    pub actor: Pubkey,
    pub authority: Pubkey,
    pub role: Role,
}

#[event]
pub struct ActorStatusChanged {
    pub actor: Pubkey,
    pub active: bool,
}

#[event]
pub struct PlotRegistered {
    pub plot: Pubkey,
    pub owner: Pubkey,
    pub area_ha_x100: u32,
    pub region: Region,
}

#[event]
pub struct PlotAttested {
    pub plot: Pubkey,
    pub verdict: Verdict,
    pub attestation: Pubkey,
}

#[event]
pub struct LotHarvested {
    pub lot: Pubkey,
    pub plot: Pubkey,
    pub grams: u64,
    pub compliant: bool,
}

#[event]
pub struct LotTransferred {
    pub lot: Pubkey,
    pub from: Pubkey,
    pub to: Pubkey,
}

#[event]
pub struct LotSplit {
    pub parent: Pubkey,
    pub child_a: Pubkey,
    pub child_b: Pubkey,
    pub grams_a: u64,
    pub grams_b: u64,
}

#[event]
pub struct LotMerged {
    pub child: Pubkey,
    pub parents: Vec<Pubkey>,
    pub grams: u64,
    pub compliant: bool,
}

#[event]
pub struct LotProcessed {
    pub parent: Pubkey,
    pub child: Pubkey,
    pub from_stage: Stage,
    pub to_stage: Stage,
    pub in_grams: u64,
    pub out_grams: u64,
}

#[event]
pub struct LotShipped {
    pub lot: Pubkey,
    pub exporter: Pubkey,
    pub importer: Pubkey,
    pub dds_hash: [u8; 32],
}
