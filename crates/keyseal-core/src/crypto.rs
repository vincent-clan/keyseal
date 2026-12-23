use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::{CoreError, Result};
use crate::model::Vault;

pub const VAULT_FORMAT_VERSION: u32 = 1;
pub const KDF_ALGORITHM: &str = "argon2id";
pub const CIPHER_ALGORITHM: &str = "xchacha20poly1305";
// OWASP's baseline Argon2id configuration (19 MiB, 2 iterations, 1 lane).
pub const DEFAULT_M_COST_KIB: u32 = 19 * 1024;
pub const DEFAULT_T_COST: u32 = 2;
pub const DEFAULT_P_COST: u32 = 1;
/// Upper bounds protect unlock from hostile KDF parameters in a tampered file.
pub const MAX_M_COST_KIB: u32 = 512 * 1024;
pub const MAX_T_COST: u32 = 10;
pub const MAX_P_COST: u32 = 8;
pub const KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 24;

const AAD: &[u8] = b"keyseal-vault:v1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KdfParams {
    pub algorithm: String,
    /// Base64 (standard) encoded salt.
    pub salt: String,
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl KdfParams {
    /// Fresh random salt with the default Argon2id cost.
    pub fn generate() -> Self {
        let mut salt = [0u8; SALT_LEN];
        OsRng.fill_bytes(&mut salt);
        Self {
            algorithm: KDF_ALGORITHM.to_string(),
            salt: STANDARD.encode(salt),
            m_cost_kib: DEFAULT_M_COST_KIB,
            t_cost: DEFAULT_T_COST,
            p_cost: DEFAULT_P_COST,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CipherParams {
    pub algorithm: String,
    /// Base64 (standard) encoded 24-byte XChaCha20 nonce.
    pub nonce: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultFile {
    pub format_version: u32,
    pub kdf: KdfParams,
    pub cipher: CipherParams,
    /// Base64 (standard) encoded XChaCha20-Poly1305 ciphertext (includes tag).
    pub ciphertext: String,
}

/// Derives a 256-bit vault key using Argon2id.
pub fn derive_key(password: &str, kdf: &KdfParams) -> Result<Zeroizing<[u8; KEY_LEN]>> {
    if kdf.algorithm != KDF_ALGORITHM {
        return Err(CoreError::CorruptVault(format!(
            "不支持的密钥派生算法：{}",
            kdf.algorithm
        )));
    }
    let salt = STANDARD
        .decode(&kdf.salt)
        .map_err(|_| CoreError::CorruptVault("KDF 盐值格式无效".into()))?;
    if salt.len() < SALT_LEN {
        return Err(CoreError::CorruptVault("KDF 盐值长度不足".into()));
    }
    if kdf.m_cost_kib == 0 || kdf.m_cost_kib > MAX_M_COST_KIB {
        return Err(CoreError::CorruptVault("KDF 内存参数超出允许范围".into()));
    }
    if kdf.t_cost == 0 || kdf.t_cost > MAX_T_COST {
        return Err(CoreError::CorruptVault("KDF 迭代参数超出允许范围".into()));
    }
    if kdf.p_cost == 0 || kdf.p_cost > MAX_P_COST {
        return Err(CoreError::CorruptVault("KDF 并行度参数超出允许范围".into()));
    }

    let params = Params::new(kdf.m_cost_kib, kdf.t_cost, kdf.p_cost, Some(KEY_LEN))
        .map_err(|err| CoreError::CorruptVault(format!("Argon2 参数无效：{err}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    argon2
        .hash_password_into(password.as_bytes(), &salt, &mut key[..])
        .map_err(|err| CoreError::CorruptVault(format!("密钥派生失败：{err}")))?;
    Ok(key)
}

pub fn encrypt_payload(vault: &Vault, key: &[u8; KEY_LEN]) -> Result<(CipherParams, String)> {
    let plaintext = Zeroizing::new(serde_json::to_vec(vault)?);
    let mut nonce = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce);
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| CoreError::InvalidKey("无法初始化加密器".into()))?;
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &plaintext,
                aad: AAD,
            },
        )
        .map_err(|_| CoreError::InvalidKey("加密保险库失败".into()))?;
    Ok((
        CipherParams {
            algorithm: CIPHER_ALGORITHM.to_string(),
            nonce: STANDARD.encode(nonce),
        },
        STANDARD.encode(ciphertext),
    ))
}

pub fn decrypt_payload(
    cipher: &CipherParams,
    ciphertext_b64: &str,
    key: &[u8; KEY_LEN],
) -> Result<Vault> {
    if cipher.algorithm != CIPHER_ALGORITHM {
        return Err(CoreError::CorruptVault(format!(
            "不支持的加密算法：{}",
            cipher.algorithm
        )));
    }
    let nonce = STANDARD
        .decode(&cipher.nonce)
        .map_err(|_| CoreError::CorruptVault("Nonce 格式无效".into()))?;
    if nonce.len() != NONCE_LEN {
        return Err(CoreError::CorruptVault("Nonce 长度无效".into()));
    }
    let ciphertext = STANDARD
        .decode(ciphertext_b64)
        .map_err(|_| CoreError::CorruptVault("密文格式无效".into()))?;
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| CoreError::InvalidKey("无法初始化解密器".into()))?;
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: AAD,
                },
            )
            .map_err(|_| CoreError::InvalidPasswordOrCorrupt)?,
    );
    let vault: Vault = serde_json::from_slice(&plaintext)
        .map_err(|err| CoreError::CorruptVault(format!("明文 JSON 无效：{err}")))?;
    Ok(vault)
}

/// Builds a complete envelope for `vault` using a fresh salt and key.
pub fn encrypt_new_envelope(
    vault: &Vault,
    password: &str,
) -> Result<(VaultFile, Zeroizing<[u8; KEY_LEN]>, KdfParams)> {
    let kdf = KdfParams::generate();
    let key = derive_key(password, &kdf)?;
    let (cipher, ciphertext) = encrypt_payload(vault, &key)?;
    let file = VaultFile {
        format_version: VAULT_FORMAT_VERSION,
        kdf: kdf.clone(),
        cipher,
        ciphertext,
    };
    Ok((file, key, kdf))
}
