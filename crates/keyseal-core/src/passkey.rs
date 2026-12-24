use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{CoreError, Result};
use crate::model::now_unix;

/// COSE algorithm identifier for ECDSA w/ SHA-256 on P-256.
pub const ALG_ES256: i32 = -7;
const EXPORT_FORMAT: &str = "keyseal.passkey";
const EXPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PasskeyData {
    /// WebAuthn relying party ID (a canonical domain, e.g. `example.com`).
    pub rp_id: String,
    #[serde(default)]
    pub rp_name: String,
    pub user_name: String,
    #[serde(default)]
    pub user_display_name: String,
    /// Base64url (no padding) of the WebAuthn user handle.
    pub user_handle_b64: String,
    /// Base64url (no padding) of the credential ID.
    pub credential_id_b64: String,
    /// Base64url (no padding) of the 32-byte P-256 private scalar.
    /// This is the secret half of the passkey and is only ever stored inside
    /// the encrypted vault or inside an explicit user-requested export.
    pub private_key_b64: String,
    /// Base64url (no padding) CBOR COSE_Key for the public key.
    pub public_key_cose_b64: String,
    pub algorithm: i32,
    pub sign_count: u32,
    pub discoverable: bool,
    pub backup_eligible: bool,
    pub backup_state: bool,
    #[serde(default)]
    pub last_used_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasskeyAssertion {
    /// WebAuthn authenticator data (37 bytes for assertions without extensions).
    pub authenticator_data: Vec<u8>,
    /// ASN.1 DER encoded ES256 signature.
    pub signature_der: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasskeyAttestation {
    /// `authData` with attested credential data appended (registration).
    pub auth_data: Vec<u8>,
    /// CBOR `attestationObject` with `fmt: "none"` and an empty statement.
    pub attestation_object: Vec<u8>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PasskeyExport {
    format: String,
    version: u32,
    exported_at: i64,
    passkey: PasskeyData,
}

impl PasskeyData {
    /// Generates a real ES256 (P-256) WebAuthn credential. The private key never
    /// leaves this struct except when the user explicitly exports the passkey.
    pub fn generate(
        rp_id: &str,
        rp_name: &str,
        user_name: &str,
        user_display_name: &str,
        discoverable: bool,
        backup_eligible: bool,
    ) -> Result<Self> {
        let rp_id = normalize_rp_id(rp_id)?;
        let user_name = user_name.trim();
        if user_name.is_empty() {
            return Err(CoreError::InvalidInput("用户名不能为空".into()));
        }
        let rp_name = rp_name.trim();
        let user_display_name = user_display_name.trim();
        if user_name.chars().count() > 256
            || rp_name.chars().count() > 256
            || user_display_name.chars().count() > 256
        {
            return Err(CoreError::InvalidInput("名称或用户名过长".into()));
        }

        let mut rng = OsRng;
        let signing_key = SigningKey::random(&mut rng);
        let cose = cose_public_key(&signing_key.verifying_key())?;
        let mut user_handle = [0u8; 16];
        let mut credential_id = [0u8; 32];
        rng.fill_bytes(&mut user_handle);
        rng.fill_bytes(&mut credential_id);

        Ok(Self {
            rp_name: if rp_name.is_empty() {
                rp_id.clone()
            } else {
                rp_name.to_string()
            },
            rp_id,
            user_name: user_name.to_string(),
            user_display_name: if user_display_name.is_empty() {
                user_name.to_string()
            } else {
                user_display_name.to_string()
            },
            user_handle_b64: URL_SAFE_NO_PAD.encode(user_handle),
            credential_id_b64: URL_SAFE_NO_PAD.encode(credential_id),
            private_key_b64: URL_SAFE_NO_PAD.encode(signing_key.to_bytes()),
            public_key_cose_b64: URL_SAFE_NO_PAD.encode(cose),
            algorithm: ALG_ES256,
            sign_count: 0,
            discoverable,
            backup_eligible,
            backup_state: backup_eligible,
            last_used_at: None,
        })
    }

    pub fn validate(&self) -> Result<()> {
        let normalized = normalize_rp_id(&self.rp_id)?;
        if normalized != self.rp_id {
            return Err(CoreError::InvalidKey(format!(
                "rp_id 不是规范域名：{}",
                self.rp_id
            )));
        }
        if self.user_name.trim().is_empty() {
            return Err(CoreError::InvalidInput("用户名不能为空".into()));
        }
        if self.algorithm != ALG_ES256 {
            return Err(CoreError::InvalidKey(format!(
                "不支持的 Passkey 算法 {}（仅支持 ES256 / -7）",
                self.algorithm
            )));
        }
        if self.user_handle_b64.is_empty() || self.credential_id_b64.is_empty() {
            return Err(CoreError::InvalidKey(
                "Passkey 缺少用户句柄或凭据 ID".into(),
            ));
        }
        let user_handle = decode_b64("user_handle", &self.user_handle_b64)?;
        let credential_id = decode_b64("credential_id", &self.credential_id_b64)?;
        if user_handle.is_empty() || user_handle.len() > 64 {
            return Err(CoreError::InvalidKey("用户句柄长度无效".into()));
        }
        if !(16..=1024).contains(&credential_id.len()) {
            return Err(CoreError::InvalidKey("凭据 ID 长度无效".into()));
        }
        let signing_key = self.signing_key()?;
        let expected = URL_SAFE_NO_PAD.encode(cose_public_key(&signing_key.verifying_key())?);
        if expected != self.public_key_cose_b64 {
            return Err(CoreError::InvalidKey(
                "公钥与私钥不匹配（Passkey 数据已损坏）".into(),
            ));
        }
        if self.sign_count > 0 && self.last_used_at.is_none() {
            // Not an error; some authenticators keep counters without timestamps.
        }
        Ok(())
    }

    pub fn signing_key(&self) -> Result<SigningKey> {
        let bytes = decode_b64("private_key", &self.private_key_b64)?;
        SigningKey::from_slice(&bytes)
            .map_err(|_| CoreError::InvalidKey("P-256 私钥格式无效".into()))
    }

    pub fn verifying_key(&self) -> Result<VerifyingKey> {
        Ok(*self.signing_key()?.verifying_key())
    }

    /// DER SubjectPublicKeyInfo (SPKI) for the P-256 public key, matching
    /// `AuthenticatorAttestationResponse.getPublicKey()`.
    pub fn public_key_spki(&self) -> Result<Vec<u8>> {
        let point = self.verifying_key()?.to_encoded_point(false);
        let bytes = point.as_bytes();
        if bytes.len() != 65 || bytes[0] != 0x04 {
            return Err(CoreError::InvalidKey("无法编码 P-256 公钥".into()));
        }
        const P256_SPKI_PREFIX: [u8; 26] = [
            0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06,
            0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
        ];
        let mut out = Vec::with_capacity(P256_SPKI_PREFIX.len() + bytes.len());
        out.extend_from_slice(&P256_SPKI_PREFIX);
        out.extend_from_slice(bytes);
        Ok(out)
    }

    pub fn credential_id(&self) -> Result<Vec<u8>> {
        decode_b64("credential_id", &self.credential_id_b64)
    }

    pub fn user_handle(&self) -> Result<Vec<u8>> {
        decode_b64("user_handle", &self.user_handle_b64)
    }

    /// Builds a WebAuthn assertion over `authenticatorData || clientDataHash`.
    /// The returned signature verifies with the stored COSE public key. The
    /// caller owns sign-counter persistence.
    pub fn sign_assertion(
        &self,
        client_data_hash: &[u8; 32],
        user_verified: bool,
        sign_count: u32,
    ) -> Result<PasskeyAssertion> {
        self.validate()?;
        let rp_hash = Sha256::digest(self.rp_id.as_bytes());
        let mut authenticator_data = Vec::with_capacity(37);
        authenticator_data.extend_from_slice(&rp_hash);
        authenticator_data.push(self.flags(user_verified, false));
        authenticator_data.extend_from_slice(&sign_count.to_be_bytes());

        let signing_key = self.signing_key()?;
        let mut message = Vec::with_capacity(37 + 32);
        message.extend_from_slice(&authenticator_data);
        message.extend_from_slice(client_data_hash);
        let signature: Signature = signing_key.sign(&message);
        Ok(PasskeyAssertion {
            authenticator_data,
            signature_der: signature.to_der().as_bytes().to_vec(),
        })
    }

    /// Builds the WebAuthn registration response pieces: authenticator data
    /// carrying the attested ES256 credential and a `none` attestation object.
    pub fn registration_attestation(&self, user_verified: bool) -> Result<PasskeyAttestation> {
        self.validate()?;
        let rp_hash = Sha256::digest(self.rp_id.as_bytes());
        let credential_id = self.credential_id()?;
        let cose = decode_b64("public_key_cose", &self.public_key_cose_b64)?;
        let credential_id_len = u16::try_from(credential_id.len())
            .map_err(|_| CoreError::InvalidKey("凭据 ID 过长".into()))?;

        let mut auth_data = Vec::with_capacity(37 + 16 + 2 + credential_id.len() + cose.len());
        auth_data.extend_from_slice(&rp_hash);
        auth_data.push(self.flags(user_verified, true));
        auth_data.extend_from_slice(&self.sign_count.to_be_bytes());
        // AAGUID: all zeros for a software authenticator without a model id.
        auth_data.extend_from_slice(&[0u8; 16]);
        auth_data.extend_from_slice(&credential_id_len.to_be_bytes());
        auth_data.extend_from_slice(&credential_id);
        auth_data.extend_from_slice(&cose);

        // CBOR map(3) { "fmt": "none", "attStmt": map(0), "authData": bytes }
        let mut attestation_object = Vec::with_capacity(auth_data.len() + 32);
        attestation_object.push(0xa3);
        cbor_text(&mut attestation_object, "fmt");
        cbor_text(&mut attestation_object, "none");
        cbor_text(&mut attestation_object, "attStmt");
        attestation_object.push(0xa0);
        cbor_text(&mut attestation_object, "authData");
        cbor_bytes(&mut attestation_object, &auth_data);

        Ok(PasskeyAttestation {
            auth_data,
            attestation_object,
        })
    }

    fn flags(&self, user_verified: bool, attested_credential_data: bool) -> u8 {
        let mut flags = 0x01; // User Present
        if user_verified {
            flags |= 0x04;
        }
        if attested_credential_data {
            flags |= 0x40;
        }
        if self.backup_eligible {
            flags |= 0x08;
        }
        if self.backup_state {
            flags |= 0x10;
        }
        flags
    }

    pub fn export_bundle(&self) -> Result<String> {
        self.validate()?;
        let bundle = PasskeyExport {
            format: EXPORT_FORMAT.to_string(),
            version: EXPORT_VERSION,
            exported_at: now_unix(),
            passkey: self.clone(),
        };
        Ok(serde_json::to_string_pretty(&bundle)?)
    }

    pub fn import_bundle(json: &str) -> Result<Self> {
        let bundle: PasskeyExport = serde_json::from_str(json)
            .map_err(|err| CoreError::InvalidInput(format!("通行密钥文件格式无效：{err}")))?;
        if bundle.format != EXPORT_FORMAT {
            return Err(CoreError::InvalidInput(
                "文件不是 Keyseal 导出的通行密钥".into(),
            ));
        }
        if bundle.version != EXPORT_VERSION {
            return Err(CoreError::InvalidInput(format!(
                "不支持的通行密钥导出版本：{}",
                bundle.version
            )));
        }
        bundle.passkey.validate()?;
        Ok(bundle.passkey)
    }
}

/// Normalizes user input such as `https://Example.com/login` into the
/// WebAuthn relying party ID `example.com`.
pub fn normalize_rp_id(input: &str) -> Result<String> {
    let mut raw = input.trim().to_ascii_lowercase();
    if let Some(rest) = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))
    {
        raw = rest.to_string();
    } else if raw.contains("://") {
        return Err(CoreError::InvalidInput(
            "网站标识只填写域名，例如 example.com".into(),
        ));
    }
    let host = raw.split('/').next().unwrap_or("").trim();
    if host.is_empty() {
        return Err(CoreError::InvalidInput("网站标识不能为空".into()));
    }
    if host.contains('@') || host.contains(':') || host.contains('?') || host.contains('#') {
        return Err(CoreError::InvalidInput(
            "网站标识只填写域名（不含端口、路径或参数），例如 example.com".into(),
        ));
    }
    let host = host.trim_end_matches('.');
    if host.is_empty() || host.len() > 253 {
        return Err(CoreError::InvalidInput("网站标识长度无效".into()));
    }
    for label in host.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err(CoreError::InvalidInput("网站标识的域名段无效".into()));
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err(CoreError::InvalidInput(
                "域名段不能以连字符开头或结尾".into(),
            ));
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(CoreError::InvalidInput(
                "域名只能包含字母、数字和连字符（IDN 请使用 Punycode）".into(),
            ));
        }
    }
    Ok(host.to_string())
}

fn decode_b64(field: &str, value: &str) -> Result<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| CoreError::InvalidKey(format!("{field} 不是有效的 Base64url")))
}

fn cose_public_key(verifying_key: &VerifyingKey) -> Result<Vec<u8>> {
    let point = verifying_key.to_encoded_point(false);
    let bytes = point.as_bytes();
    if bytes.len() != 65 || bytes[0] != 0x04 {
        return Err(CoreError::InvalidKey("无法编码 P-256 公钥".into()));
    }
    let x = &bytes[1..33];
    let y = &bytes[33..65];

    // COSE_Key for EC2 / P-256 / ES256:
    // {1: 2, 3: -7, -1: 1, -2: x(32), -3: y(32)}
    let mut out = Vec::with_capacity(77);
    out.push(0xa5); // map(5)
    cbor_int(&mut out, 1);
    cbor_int(&mut out, 2);
    cbor_int(&mut out, 3);
    cbor_int(&mut out, i64::from(ALG_ES256));
    cbor_int(&mut out, -1);
    cbor_int(&mut out, 1);
    cbor_int(&mut out, -2);
    cbor_bytes(&mut out, x);
    cbor_int(&mut out, -3);
    cbor_bytes(&mut out, y);
    Ok(out)
}

fn cbor_int(out: &mut Vec<u8>, value: i64) {
    if value >= 0 {
        cbor_head(out, 0, value as u64);
    } else {
        // Major type 1 encodes -1 - n.
        cbor_head(out, 1, (-1 - value) as u64);
    }
}

fn cbor_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    cbor_head(out, 2, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn cbor_text(out: &mut Vec<u8>, text: &str) {
    cbor_head(out, 3, text.len() as u64);
    out.extend_from_slice(text.as_bytes());
}

fn cbor_head(out: &mut Vec<u8>, major: u8, value: u64) {
    let prefix = major << 5;
    if value < 24 {
        out.push(prefix | value as u8);
    } else if let Ok(v) = u8::try_from(value) {
        out.push(prefix | 24);
        out.push(v);
    } else if let Ok(v) = u16::try_from(value) {
        out.push(prefix | 25);
        out.extend_from_slice(&v.to_be_bytes());
    } else if let Ok(v) = u32::try_from(value) {
        out.push(prefix | 26);
        out.extend_from_slice(&v.to_be_bytes());
    } else {
        out.push(prefix | 27);
        out.extend_from_slice(&value.to_be_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::signature::Verifier;

    #[test]
    fn normalizes_domains() {
        assert_eq!(
            normalize_rp_id("https://Example.COM/login?x=1").unwrap(),
            "example.com"
        );
        assert_eq!(normalize_rp_id("  localhost  ").unwrap(), "localhost");
        assert_eq!(
            normalize_rp_id("sub.example.co.uk.").unwrap(),
            "sub.example.co.uk"
        );
        assert!(normalize_rp_id("ftp://example.com").is_err());
        assert!(normalize_rp_id("example.com:443").is_err());
        assert!(normalize_rp_id("exa mple.com").is_err());
        assert!(normalize_rp_id("-bad.example.com").is_err());
    }

    #[test]
    fn generates_valid_es256_passkey_and_assertion() {
        let passkey = PasskeyData::generate(
            "example.com",
            "Example",
            "alice@example.com",
            "Alice",
            true,
            true,
        )
        .unwrap();
        passkey.validate().unwrap();
        assert_eq!(passkey.algorithm, -7);
        assert_eq!(passkey.rp_id, "example.com");
        assert_eq!(passkey.sign_count, 0);

        let cose = URL_SAFE_NO_PAD
            .decode(&passkey.public_key_cose_b64)
            .unwrap();
        assert_eq!(&cose[..7], &[0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01]);
        assert_eq!(cose.len(), 77);

        let client_data_hash = Sha256::digest(b"{\"type\":\"webauthn.get\"}");
        let client_data_hash: [u8; 32] = client_data_hash.into();
        let assertion = passkey.sign_assertion(&client_data_hash, true, 7).unwrap();
        assert_eq!(assertion.authenticator_data.len(), 37);
        assert_eq!(assertion.authenticator_data[32], 0x1d);
        assert_eq!(&assertion.authenticator_data[33..37], &7u32.to_be_bytes());

        let mut message = assertion.authenticator_data.clone();
        message.extend_from_slice(&client_data_hash);
        let signature = Signature::from_der(&assertion.signature_der).unwrap();
        passkey
            .verifying_key()
            .unwrap()
            .verify(&message, &signature)
            .unwrap();

        // rpIdHash is SHA-256 of the RP ID.
        assert_eq!(
            &assertion.authenticator_data[..32],
            Sha256::digest(b"example.com").as_slice()
        );
    }

    #[test]
    fn export_import_roundtrip_and_tamper_detection() {
        let passkey =
            PasskeyData::generate("login.example.org", "Example", "bob", "", false, false).unwrap();
        let bundle = passkey.export_bundle().unwrap();
        let imported = PasskeyData::import_bundle(&bundle).unwrap();
        assert_eq!(passkey, imported);

        let mut tampered: serde_json::Value = serde_json::from_str(&bundle).unwrap();
        tampered["passkey"]["private_key_b64"] =
            serde_json::Value::String(URL_SAFE_NO_PAD.encode([9u8; 32]));
        assert!(PasskeyData::import_bundle(&tampered.to_string()).is_err());

        assert!(PasskeyData::import_bundle("{}").is_err());
    }

    #[test]
    fn registration_attestation_contains_credential_and_self_attests() {
        let passkey = PasskeyData::generate(
            "example.com",
            "Example",
            "alice@example.com",
            "Alice",
            true,
            false,
        )
        .unwrap();
        let attestation = passkey.registration_attestation(true).unwrap();
        let cred_id = passkey.credential_id().unwrap();
        let cose = URL_SAFE_NO_PAD
            .decode(&passkey.public_key_cose_b64)
            .unwrap();
        assert_eq!(
            attestation.auth_data.len(),
            37 + 16 + 2 + cred_id.len() + cose.len()
        );
        assert_eq!(
            &attestation.auth_data[..32],
            Sha256::digest(b"example.com").as_slice()
        );
        assert_eq!(attestation.auth_data[32], 0x45);
        assert_eq!(&attestation.auth_data[33..37], &[0, 0, 0, 0]);
        assert_eq!(&attestation.auth_data[37..53], &[0u8; 16]);
        assert_eq!(
            u16::from_be_bytes([attestation.auth_data[53], attestation.auth_data[54]]) as usize,
            cred_id.len()
        );
        assert_eq!(&attestation.auth_data[55..55 + cred_id.len()], cred_id);
        assert_eq!(&attestation.auth_data[55 + cred_id.len()..], cose);
        let spki = passkey.public_key_spki().unwrap();
        assert_eq!(spki.len(), 91);
        assert_eq!(&spki[..2], &[0x30, 0x59]);
        assert_eq!(
            &spki[26..],
            passkey
                .verifying_key()
                .unwrap()
                .to_encoded_point(false)
                .as_bytes()
        );
        // CBOR map(3) header + "fmt"/"none" + "attStmt"/{} + "authData"/bytes.
        assert_eq!(attestation.attestation_object.first(), Some(&0xa3));
        assert!(attestation
            .attestation_object
            .windows(4)
            .any(|w| w == b"none"));
        assert!(attestation
            .attestation_object
            .windows(8)
            .any(|w| w == b"authData"));
    }

    #[test]
    fn generates_unique_credentials() {
        let a = PasskeyData::generate("example.com", "", "alice", "", true, false).unwrap();
        let b = PasskeyData::generate("example.com", "", "alice", "", true, false).unwrap();
        assert_ne!(a.credential_id_b64, b.credential_id_b64);
        assert_ne!(a.private_key_b64, b.private_key_b64);
    }
}
