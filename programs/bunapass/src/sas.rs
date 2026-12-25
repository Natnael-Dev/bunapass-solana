use anchor_lang::prelude::*;

use crate::constants::{
    SAS_ATTESTATION_DISCRIMINATOR, SAS_ATTESTATION_SEED, SAS_DATA_LEN, SAS_PROGRAM_ID,
};
use crate::errors::BunaError;
use crate::state::{Plot, Registry, Verdict};

/// Validates a SAS attestation that binds `plot` to `verdict`.
/// Every slice uses `.get()`, so malformed account data returns an error instead of panicking.
pub fn validate_attestation(
    attestation: &AccountInfo,
    registry: &Registry,
    plot: &Plot,
    plot_key: Pubkey,
    verdict: Verdict,
) -> Result<()> {
    // 1. Owned by the SAS program.
    require_keys_eq!(
        *attestation.owner,
        SAS_PROGRAM_ID,
        BunaError::InvalidAttestationOwner
    );

    // 2. Address re-derived with nonce = plot PDA.
    let (expected, _) = Pubkey::find_program_address(
        &[
            SAS_ATTESTATION_SEED,
            registry.sas_credential.as_ref(),
            registry.plot_schema.as_ref(),
            plot_key.as_ref(),
        ],
        &SAS_PROGRAM_ID,
    );
    require_keys_eq!(
        attestation.key(),
        expected,
        BunaError::AttestationAddressMismatch
    );

    let data = attestation.try_borrow_data()?;

    // 3. Discriminator.
    require!(
        data.first() == Some(&SAS_ATTESTATION_DISCRIMINATOR),
        BunaError::InvalidAttestationData
    );

    // 4. Nonce, credential and schema bindings.
    let nonce = data.get(1..33).ok_or(BunaError::InvalidAttestationData)?;
    let credential = data.get(33..65).ok_or(BunaError::InvalidAttestationData)?;
    let schema = data.get(65..97).ok_or(BunaError::InvalidAttestationData)?;
    require!(nonce == plot_key.as_ref(), BunaError::AttestationMismatch);
    require!(
        credential == registry.sas_credential.as_ref(),
        BunaError::AttestationMismatch
    );
    require!(
        schema == registry.plot_schema.as_ref(),
        BunaError::AttestationMismatch
    );

    // 5. Data length and payload.
    let len_bytes: [u8; 4] = data
        .get(97..101)
        .and_then(|s| s.try_into().ok())
        .ok_or(BunaError::InvalidAttestationData)?;
    require!(
        u32::from_le_bytes(len_bytes) as usize == SAS_DATA_LEN,
        BunaError::InvalidAttestationData
    );
    let d = data
        .get(101..101 + SAS_DATA_LEN)
        .ok_or(BunaError::InvalidAttestationData)?;

    // 6. Expiry: 0 means never.
    let expiry_bytes: [u8; 8] = data
        .get(250..258)
        .and_then(|s| s.try_into().ok())
        .ok_or(BunaError::InvalidAttestationData)?;
    let expiry = i64::from_le_bytes(expiry_bytes);
    let now = Clock::get()?.unix_timestamp;
    require!(expiry == 0 || expiry > now, BunaError::AttestationExpired);

    // 7. Verdict byte matches the instruction argument.
    require!(
        d.first() == Some(&(verdict as u8)),
        BunaError::AttestationMismatch
    );
    require!(verdict != Verdict::None, BunaError::InvalidParameter);

    // 8. geometry_hash: VecU8 length 32 at d[9..13] and the bytes at d[13..45].
    let geo_len_bytes: [u8; 4] = d
        .get(9..13)
        .and_then(|s| s.try_into().ok())
        .ok_or(BunaError::InvalidAttestationData)?;
    require!(
        u32::from_le_bytes(geo_len_bytes) == 32,
        BunaError::AttestationMismatch
    );
    let geo = d.get(13..45).ok_or(BunaError::InvalidAttestationData)?;
    require!(
        geo == plot.geometry_hash.as_ref(),
        BunaError::AttestationMismatch
    );

    // 9. A plot can be attested only once.
    require!(
        plot.status == crate::state::PlotStatus::Pending,
        BunaError::AlreadyAttested
    );

    Ok(())
}
