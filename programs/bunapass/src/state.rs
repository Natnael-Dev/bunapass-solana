use anchor_lang::prelude::*;

#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[borsh(use_discriminant = false)]
pub enum Role {
    Cooperative = 0,
    WashingStation = 1,
    Exporter = 2,
    Importer = 3,
}

#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[borsh(use_discriminant = false)]
pub enum PlotStatus {
    Pending = 0,
    Compliant = 1,
    NonCompliant = 2,
}

/// Codes stored in the attestation: 1 and 2 are compliant, 3 and 4 are non-compliant.
#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[borsh(use_discriminant = false)]
pub enum Verdict {
    None = 0,
    Low = 1,
    ReviewedCompliant = 2,
    High = 3,
    ReviewedNonCompliant = 4,
}

#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[borsh(use_discriminant = false)]
pub enum Stage {
    Cherry = 0,
    Parchment = 1,
    Green = 2,
}

#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[borsh(use_discriminant = false)]
pub enum LotStatus {
    Active = 0,
    Consumed = 1,
    Shipped = 2,
}

#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[borsh(use_discriminant = false)]
pub enum Region {
    Other = 0,
    Sidama = 1,
    Gedeo = 2,
    Jimma = 3,
    Guji = 4,
    Harar = 5,
    Limu = 6,
}

#[account]
#[derive(InitSpace)]
pub struct Registry {
    pub admin: Pubkey,
    pub verifier: Pubkey,
    pub sas_credential: Pubkey,
    pub plot_schema: Pubkey,
    pub yield_cap_g_per_ha: u64,
    pub ratio_cherry_to_parchment_bps: u16,
    pub ratio_parchment_to_green_bps: u16,
    pub season: u16,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Actor {
    pub authority: Pubkey,
    pub role: Role,
    pub name_hash: [u8; 32],
    pub active: bool,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Plot {
    pub plot_id: [u8; 16],
    /// Actor PDA of the owning cooperative.
    pub owner: Pubkey,
    pub geometry_hash: [u8; 32],
    pub farmer_code_hash: [u8; 32],
    pub area_ha_x100: u32,
    pub region: Region,
    pub status: PlotStatus,
    pub verdict: Verdict,
    /// Default until attested.
    pub attestation: Pubkey,
    pub season: u16,
    pub harvested_g: u64,
    pub created_at: i64,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Lot {
    pub lot_id: [u8; 16],
    /// Actor PDA of the current holder.
    pub holder: Pubkey,
    pub stage: Stage,
    pub grams: u64,
    pub compliant: bool,
    /// Default unless harvested directly from a plot.
    pub source_plot: Pubkey,
    #[max_len(8)]
    pub parents: Vec<Pubkey>,
    pub status: LotStatus,
    pub dds_hash: [u8; 32],
    pub created_at: i64,
    pub bump: u8,
}
