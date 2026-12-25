use anchor_lang::prelude::*;

pub const SEED_REGISTRY: &[u8] = b"registry";
pub const SEED_ACTOR: &[u8] = b"actor";
pub const SEED_PLOT: &[u8] = b"plot";
pub const SEED_LOT: &[u8] = b"lot";

/// Solana Attestation Service program (same address on devnet and mainnet).
pub const SAS_PROGRAM_ID: Pubkey = pubkey!("22zoJMtdu4tQc2PzL74ZUT7FrwgB1Udec8DdW4yw4BdG");
pub const SAS_ATTESTATION_SEED: &[u8] = b"attestation";
pub const SAS_ATTESTATION_DISCRIMINATOR: u8 = 2;
/// Byte length of the BUNAPASS_PLOT_COMPLIANCE attestation `data` payload.
pub const SAS_DATA_LEN: usize = 117;

pub const MAX_PARENTS: usize = 8;
pub const MIN_MERGE_PARENTS: usize = 2;
pub const MAX_AREA_HA_X100: u32 = 10_000; // 100 ha
pub const BPS_DENOMINATOR: u64 = 10_000;
