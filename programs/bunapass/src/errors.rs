use anchor_lang::prelude::*;

#[error_code]
pub enum BunaError {
    #[msg("Signer is not authorised for this action")]
    Unauthorized,
    #[msg("Invalid parameter")]
    InvalidParameter,
    #[msg("Actor role is not allowed to perform this action")]
    InvalidRole,
    #[msg("Actor is inactive")]
    ActorInactive,
    #[msg("Plot area is out of range")]
    InvalidArea,
    #[msg("Plot has not been attested")]
    PlotNotAttested,
    #[msg("Plot has already been attested")]
    AlreadyAttested,
    #[msg("Attestation account is not owned by the SAS program")]
    InvalidAttestationOwner,
    #[msg("Attestation address does not match the plot binding")]
    AttestationAddressMismatch,
    #[msg("Attestation data is malformed")]
    InvalidAttestationData,
    #[msg("Attestation contents do not match the plot or verdict")]
    AttestationMismatch,
    #[msg("Attestation has expired")]
    AttestationExpired,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Harvest would exceed the plot yield cap")]
    YieldCapExceeded,
    #[msg("Lot is not active")]
    LotNotActive,
    #[msg("Lot transfer between these roles is not allowed")]
    InvalidTransfer,
    #[msg("Split amounts do not conserve the lot mass")]
    MassBalanceViolation,
    #[msg("Merge requires between 2 and 8 distinct parent lots")]
    InvalidParentCount,
    #[msg("Duplicate parent lot")]
    DuplicateParent,
    #[msg("Account is not a valid writable BunaPass lot")]
    InvalidLotAccount,
    #[msg("Parent lots must share the same stage")]
    StageMismatch,
    #[msg("Lot stage does not allow this action")]
    InvalidStage,
    #[msg("Processing output exceeds the allowed yield ratio")]
    RatioExceeded,
    #[msg("Lot is not compliant")]
    NotCompliant,
    #[msg("Arithmetic overflow")]
    MathOverflow,
}
