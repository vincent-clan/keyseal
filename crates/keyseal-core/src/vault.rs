use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::crypto::{
    decrypt_payload, derive_key, encrypt_new_envelope, encrypt_payload, KdfParams, VaultFile,
    CIPHER_ALGORITHM, KDF_ALGORITHM, KEY_LEN, VAULT_FORMAT_VERSION,
};
use crate::error::{CoreError, Result};
use crate::model::{Vault, VAULT_SCHEMA_VERSION};

pub const MIN_MASTER_PASSWORD_CHARS: usize = 8;
pub const MAX_MASTER_PASSWORD_BYTES: usize = 1024;
const MAX_VAULT_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// An unlocked vault plus the key material required to re-encrypt it.
/// Dropping the session zeroizes the derived key.
pub struct VaultSession {
    vault: Vault,
    path: PathBuf,
    key: Zeroizing<[u8; KEY_LEN]>,
    kdf: KdfParams,
}

impl std::fmt::Debug for VaultSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VaultSession")
            .field("path", &self.path)
            .field("kdf", &self.kdf)
            .field("key", &"<redacted>")
            .field("vault", &self.vault)
            .finish()
    }
}

impl VaultSession {
    pub fn create(path: impl Into<PathBuf>, master_password: &str) -> Result<Self> {
        validate_master_password(master_password)?;
        let path = path.into();
        if path.exists() {
            return Err(CoreError::VaultExists(path));
        }
        let vault = Vault::new();
        let (file, key, kdf) = encrypt_new_envelope(&vault, master_password)?;
        write_vault_file(&path, &file)?;
        Ok(Self {
            vault,
            path,
            key,
            kdf,
        })
    }

    pub fn open(path: impl Into<PathBuf>, master_password: &str) -> Result<Self> {
        let path = path.into();
        let file = read_vault_file(&path)?;
        let key = derive_key(master_password, &file.kdf)?;
        let vault = decrypt_payload(&file.cipher, &file.ciphertext, &key)?;
        if vault.schema_version != VAULT_SCHEMA_VERSION {
            return Err(CoreError::UnsupportedFormat(vault.schema_version));
        }
        Ok(Self {
            vault,
            path,
            key,
            kdf: file.kdf,
        })
    }

    pub fn vault(&self) -> &Vault {
        &self.vault
    }

    pub fn vault_mut(&mut self) -> &mut Vault {
        &mut self.vault
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn kdf(&self) -> &KdfParams {
        &self.kdf
    }

    /// Re-encrypts the current vault with a fresh nonce and atomically replaces
    /// the vault file.
    pub fn save(&mut self) -> Result<()> {
        self.vault.updated_at = crate::model::now_unix();
        let (cipher, ciphertext) = encrypt_payload(&self.vault, &self.key)?;
        let file = VaultFile {
            format_version: VAULT_FORMAT_VERSION,
            kdf: self.kdf.clone(),
            cipher,
            ciphertext,
        };
        write_vault_file(&self.path, &file)
    }

    /// Verifies the current master password and re-encrypts the vault with a
    /// new random salt and key. On failure the existing session and file stay
    /// untouched.
    pub fn change_master_password(&mut self, current: &str, new: &str) -> Result<()> {
        validate_master_password(new)?;
        let current_key = derive_key(current, &self.kdf)?;
        let matches: bool = current_key.as_slice().ct_eq(self.key.as_slice()).into();
        if !matches {
            return Err(CoreError::InvalidPassword);
        }
        self.vault.updated_at = crate::model::now_unix();
        let (file, new_key, new_kdf) = encrypt_new_envelope(&self.vault, new)?;
        write_vault_file(&self.path, &file)?;
        self.key = new_key;
        self.kdf = new_kdf;
        Ok(())
    }

    pub fn verify_master_password(&self, password: &str) -> Result<bool> {
        let key = derive_key(password, &self.kdf)?;
        Ok(key.as_slice().ct_eq(self.key.as_slice()).into())
    }

    /// Writes an encrypted copy of the current vault to `destination`.
    pub fn export_vault_file(&mut self, destination: &Path) -> Result<()> {
        self.save()?;
        let bytes = fs::read(&self.path)?;
        write_atomic(destination, &bytes)
    }
}

/// Validates that `path` is a readable Keyseal vault envelope without
/// requesting the master password. This is used before importing a portable
/// vault file from another device.
pub fn validate_vault_file(path: &Path) -> Result<()> {
    let bytes = read_vault_bytes(path)?;
    let file = parse_vault_file(&bytes)?;
    validate_vault_envelope(&file)
}

/// Copies an encrypted vault file to `destination` while keeping the exact
/// encrypted bytes. The imported file can be opened with the same master
/// password as the source vault.
pub fn import_vault_file(source: &Path, destination: &Path) -> Result<()> {
    if same_file_path(source, destination) {
        return Err(CoreError::InvalidInput(
            "源文件与目标保险库不能是同一个文件".into(),
        ));
    }
    let bytes = read_vault_bytes(source)?;
    let file = parse_vault_file(&bytes)?;
    validate_vault_envelope(&file)?;
    write_atomic(destination, &bytes)
}

pub fn validate_master_password(password: &str) -> Result<()> {
    let chars = password.chars().count();
    if chars < MIN_MASTER_PASSWORD_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "主密码至少需要 {MIN_MASTER_PASSWORD_CHARS} 个字符"
        )));
    }
    if password.len() > MAX_MASTER_PASSWORD_BYTES {
        return Err(CoreError::InvalidInput("主密码过长".into()));
    }
    Ok(())
}

fn write_vault_file(path: &Path, file: &VaultFile) -> Result<()> {
    let bytes = serde_json::to_vec(file)?;
    write_atomic(path, &bytes)
}

fn read_vault_bytes(path: &Path) -> Result<Vec<u8>> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(CoreError::VaultNotFound(path.to_path_buf()));
        }
        Err(err) => return Err(CoreError::Io(err)),
    };
    if metadata.len() > MAX_VAULT_FILE_BYTES {
        return Err(CoreError::CorruptVault("保险库文件异常巨大".into()));
    }
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            Err(CoreError::VaultNotFound(path.to_path_buf()))
        }
        Err(err) => Err(CoreError::Io(err)),
    }
}

fn read_vault_file(path: &Path) -> Result<VaultFile> {
    let bytes = read_vault_bytes(path)?;
    parse_vault_file(&bytes)
}

fn parse_vault_file(bytes: &[u8]) -> Result<VaultFile> {
    let file: VaultFile = serde_json::from_slice(bytes)
        .map_err(|err| CoreError::CorruptVault(format!("信封 JSON 无效：{err}")))?;
    if file.format_version != VAULT_FORMAT_VERSION {
        return Err(CoreError::UnsupportedFormat(file.format_version));
    }
    Ok(file)
}

fn validate_vault_envelope(file: &VaultFile) -> Result<()> {
    if file.kdf.algorithm != KDF_ALGORITHM {
        return Err(CoreError::CorruptVault(format!(
            "不支持的密钥派生算法：{}",
            file.kdf.algorithm
        )));
    }
    if file.cipher.algorithm != CIPHER_ALGORITHM {
        return Err(CoreError::CorruptVault(format!(
            "不支持的加密算法：{}",
            file.cipher.algorithm
        )));
    }
    if file.ciphertext.is_empty() {
        return Err(CoreError::CorruptVault("密文为空".into()));
    }
    Ok(())
}

fn same_file_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    matches!(
        (fs::canonicalize(a), fs::canonicalize(b)),
        (Ok(a), Ok(b)) if a == b
    )
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    temp.flush()?;
    temp.as_file().sync_all()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        temp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    temp.persist(path).map_err(|err| CoreError::Io(err.error))?;
    Ok(())
}
