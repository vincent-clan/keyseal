//! Core engine for the Keyseal app.
//!
//! This crate is UI-agnostic so the same vault, TOTP and passkey logic can be
//! reused by mobile shells (UniFFI, JNI, Swift FFI) without depending on egui.

pub mod crypto;
pub mod error;
pub mod generator;
pub mod model;
pub mod passkey;
pub mod qr;
pub mod storage;
pub mod totp;
pub mod vault;

pub use error::{CoreError, Result};
pub use model::{
    Item, ItemData, ItemKind, LoginData, SecureNoteData, Vault, VaultSettings, VAULT_SCHEMA_VERSION,
};
pub use passkey::{PasskeyAssertion, PasskeyAttestation, PasskeyData, ALG_ES256};
pub use totp::{generate_recovery_codes, TotpAlgorithm, TotpCode, TotpConfig};
pub use vault::{import_vault_file, validate_master_password, validate_vault_file, VaultSession};
