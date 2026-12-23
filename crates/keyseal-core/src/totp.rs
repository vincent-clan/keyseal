use std::collections::HashMap;

use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, Mac};
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use rand::rngs::OsRng;
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Sha256, Sha512};
use url::form_urlencoded;

use crate::error::{CoreError, Result};

pub const DEFAULT_DIGITS: u8 = 6;
pub const DEFAULT_PERIOD: u64 = 30;
pub const MIN_DIGITS: u8 = 6;
pub const MAX_DIGITS: u8 = 8;
pub const MAX_PERIOD: u64 = 300;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TotpAlgorithm {
    #[default]
    Sha1,
    Sha256,
    Sha512,
}

impl TotpAlgorithm {
    pub const ALL: [Self; 3] = [Self::Sha1, Self::Sha256, Self::Sha512];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sha1 => "SHA1",
            Self::Sha256 => "SHA256",
            Self::Sha512 => "SHA512",
        }
    }

    pub fn parse(value: &str) -> Result<Self> {
        match value
            .trim()
            .to_ascii_uppercase()
            .replace(['-', '_'], "")
            .as_str()
        {
            "SHA1" => Ok(Self::Sha1),
            "SHA256" => Ok(Self::Sha256),
            "SHA512" => Ok(Self::Sha512),
            _ => Err(CoreError::InvalidOtpauth(format!(
                "不支持的哈希算法 {value:?}（支持 SHA1 / SHA256 / SHA512）"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TotpConfig {
    #[serde(default)]
    pub issuer: String,
    #[serde(default)]
    pub account: String,
    pub secret: String,
    #[serde(default)]
    pub algorithm: TotpAlgorithm,
    #[serde(default = "default_digits")]
    pub digits: u8,
    #[serde(default = "default_period")]
    pub period: u64,
    #[serde(default)]
    pub recovery_codes: Vec<String>,
}

fn default_digits() -> u8 {
    DEFAULT_DIGITS
}

fn default_period() -> u64 {
    DEFAULT_PERIOD
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpCode {
    pub code: String,
    /// Whole seconds until the current code expires (1..=period).
    pub remaining: u64,
    pub period: u64,
}

impl TotpCode {
    /// Fraction of the current step still remaining, 0.0..=1.0.
    pub fn fraction_remaining(&self) -> f32 {
        if self.period == 0 {
            0.0
        } else {
            self.remaining as f32 / self.period as f32
        }
    }

    pub fn pretty(&self) -> String {
        if self.code.len() == 6 {
            format!("{} {}", &self.code[..3], &self.code[3..])
        } else {
            self.code.clone()
        }
    }
}

impl TotpConfig {
    pub fn new(
        issuer: impl Into<String>,
        account: impl Into<String>,
        secret: &str,
        algorithm: TotpAlgorithm,
        digits: u8,
        period: u64,
    ) -> Result<Self> {
        let config = Self {
            issuer: issuer.into().trim().to_string(),
            account: account.into().trim().to_string(),
            secret: normalize_secret(secret)?,
            algorithm,
            digits,
            period,
            recovery_codes: Vec::new(),
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<()> {
        decode_secret(&self.secret)?;
        if !(MIN_DIGITS..=MAX_DIGITS).contains(&self.digits) {
            return Err(CoreError::InvalidInput(format!(
                "验证码位数需在 {MIN_DIGITS} 到 {MAX_DIGITS} 之间"
            )));
        }
        if self.period == 0 || self.period > MAX_PERIOD {
            return Err(CoreError::InvalidInput(format!(
                "刷新周期需在 1 到 {MAX_PERIOD} 秒之间"
            )));
        }
        if self.issuer.chars().count() > 256 || self.account.chars().count() > 256 {
            return Err(CoreError::InvalidInput("签发方或账号名称过长".into()));
        }
        if self.recovery_codes.len() > 100 {
            return Err(CoreError::InvalidInput("恢复码数量不能超过 100 条".into()));
        }
        Ok(())
    }

    pub fn secret_bytes(&self) -> Result<Vec<u8>> {
        decode_secret(&self.secret)
    }

    /// Computes the TOTP code for a Unix timestamp in seconds.
    pub fn code_at(&self, unix_time: u64) -> Result<TotpCode> {
        self.validate()?;
        let secret = self.secret_bytes()?;
        let counter = unix_time / self.period;
        let remainder = unix_time % self.period;
        let digest = hmac_digest(self.algorithm, &secret, &counter.to_be_bytes());
        let offset = (digest[digest.len() - 1] & 0x0f) as usize;
        if offset + 4 > digest.len() {
            return Err(CoreError::InvalidInput("HMAC 摘要长度异常".into()));
        }
        let binary = ((u32::from(digest[offset]) & 0x7f) << 24)
            | (u32::from(digest[offset + 1]) << 16)
            | (u32::from(digest[offset + 2]) << 8)
            | u32::from(digest[offset + 3]);
        let otp = binary % 10u32.pow(u32::from(self.digits));
        Ok(TotpCode {
            code: format!("{:0width$}", otp, width = usize::from(self.digits)),
            remaining: self.period - remainder,
            period: self.period,
        })
    }

    pub fn code_now(&self) -> Result<TotpCode> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| CoreError::InvalidInput("系统时间早于 Unix 纪元".into()))?
            .as_secs();
        self.code_at(now)
    }

    /// Parses `otpauth://totp/...` URIs as produced by QR codes from services.
    pub fn from_otpauth_uri(uri: &str) -> Result<Self> {
        let uri = uri.trim();
        let prefix = uri.get(..10).unwrap_or(uri);
        if !prefix.eq_ignore_ascii_case("otpauth://") {
            return Err(CoreError::InvalidOtpauth(
                "二维码内容不是 otpauth:// 链接".into(),
            ));
        }
        let rest = uri.get(10..).unwrap_or("");
        let (kind_and_label, query) = rest.split_once('?').unwrap_or((rest, ""));
        let (kind, label_raw) = kind_and_label
            .split_once('/')
            .unwrap_or((kind_and_label, ""));
        if !kind.eq_ignore_ascii_case("totp") {
            return Err(CoreError::InvalidOtpauth(format!(
                "仅支持 TOTP，不支持 {}",
                if kind.is_empty() {
                    "未知类型"
                } else {
                    kind
                }
            )));
        }

        let mut params: HashMap<String, String> = HashMap::new();
        for (key, value) in form_urlencoded::parse(query.as_bytes()) {
            params.insert(key.to_ascii_lowercase(), value.into_owned());
        }

        let secret_raw = params
            .get("secret")
            .ok_or_else(|| CoreError::InvalidOtpauth("缺少 secret 参数".into()))?;
        let secret = normalize_secret(secret_raw)?;

        let digits = match params.get("digits") {
            Some(raw) if !raw.trim().is_empty() => raw
                .trim()
                .parse::<u8>()
                .map_err(|_| CoreError::InvalidOtpauth("digits 参数无效".into()))?,
            _ => DEFAULT_DIGITS,
        };
        let period = match params.get("period") {
            Some(raw) if !raw.trim().is_empty() => raw
                .trim()
                .parse::<u64>()
                .map_err(|_| CoreError::InvalidOtpauth("period 参数无效".into()))?,
            _ => DEFAULT_PERIOD,
        };
        let algorithm = match params.get("algorithm") {
            Some(raw) if !raw.trim().is_empty() => TotpAlgorithm::parse(raw)?,
            _ => TotpAlgorithm::Sha1,
        };

        let decode_part = |raw: &str| -> Result<String> {
            percent_decode_str(raw)
                .decode_utf8()
                .map(|value| value.trim().to_string())
                .map_err(|_| CoreError::InvalidOtpauth("标签不是有效的 UTF-8".into()))
        };
        let (label_issuer_raw, label_account_raw) = match label_raw.split_once(':') {
            Some((issuer, account)) => (issuer, account),
            None => ("", label_raw),
        };
        let label_issuer = decode_part(label_issuer_raw)?;
        let label_account = decode_part(label_account_raw)?;
        let query_issuer = params
            .get("issuer")
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let issuer = query_issuer.unwrap_or(label_issuer);

        let config = Self {
            issuer,
            account: label_account,
            secret,
            algorithm,
            digits,
            period,
            recovery_codes: Vec::new(),
        };
        config.validate()?;
        Ok(config)
    }

    pub fn to_otpauth_uri(&self) -> Result<String> {
        self.validate()?;
        let enc = |value: &str| utf8_percent_encode(value, NON_ALPHANUMERIC).to_string();
        let label = match (self.issuer.is_empty(), self.account.is_empty()) {
            (false, false) => format!("{}:{}", enc(&self.issuer), enc(&self.account)),
            (false, true) => enc(&self.issuer),
            (true, false) => enc(&self.account),
            (true, true) => return Err(CoreError::InvalidInput("签发方和账号不能同时为空".into())),
        };
        let mut uri = format!("otpauth://totp/{label}?secret={}", self.secret);
        if !self.issuer.is_empty() {
            uri.push_str("&issuer=");
            uri.push_str(&enc(&self.issuer));
        }
        uri.push_str(&format!(
            "&algorithm={}&digits={}&period={}",
            self.algorithm.as_str(),
            self.digits,
            self.period
        ));
        Ok(uri)
    }

    /// A human-friendly title derived from issuer and account.
    pub fn suggested_title(&self) -> String {
        match (self.issuer.is_empty(), self.account.is_empty()) {
            (false, false) => format!("{} ({})", self.issuer, self.account),
            (false, true) => self.issuer.clone(),
            (true, false) => self.account.clone(),
            (true, true) => "验证码".to_string(),
        }
    }
}

pub fn normalize_secret(raw: &str) -> Result<String> {
    let bytes = decode_secret(raw)?;
    Ok(BASE32_NOPAD.encode(&bytes))
}

fn decode_secret(raw: &str) -> Result<Vec<u8>> {
    let mut cleaned: String = raw
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-')
        .map(|ch| ch.to_ascii_uppercase())
        .collect();
    while cleaned.ends_with('=') {
        cleaned.pop();
    }
    if cleaned.is_empty() {
        return Err(CoreError::InvalidInput("TOTP 密钥不能为空".into()));
    }
    if cleaned.contains('=') {
        return Err(CoreError::InvalidInput(
            "TOTP 密钥的 Base32 填充格式无效".into(),
        ));
    }
    let bytes = BASE32_NOPAD
        .decode(cleaned.as_bytes())
        .map_err(|_| CoreError::InvalidInput("TOTP 密钥不是有效的 Base32".into()))?;
    if bytes.is_empty() {
        return Err(CoreError::InvalidInput("TOTP 密钥不能为空".into()));
    }
    Ok(bytes)
}

fn hmac_digest(algorithm: TotpAlgorithm, key: &[u8], message: &[u8]) -> Vec<u8> {
    match algorithm {
        TotpAlgorithm::Sha1 => {
            let mut mac = Hmac::<Sha1>::new_from_slice(key).expect("HMAC accepts any key length");
            mac.update(message);
            mac.finalize().into_bytes().to_vec()
        }
        TotpAlgorithm::Sha256 => {
            let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
            mac.update(message);
            mac.finalize().into_bytes().to_vec()
        }
        TotpAlgorithm::Sha512 => {
            let mut mac = Hmac::<Sha512>::new_from_slice(key).expect("HMAC accepts any key length");
            mac.update(message);
            mac.finalize().into_bytes().to_vec()
        }
    }
}

const RECOVERY_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Creates local backup codes in `XXXX-XXXX` format. They are stored with the
/// TOTP entry so the user can keep the codes a service issued alongside it.
pub fn generate_recovery_codes(count: usize) -> Vec<String> {
    let count = count.clamp(1, 50);
    let mut rng = OsRng;
    (0..count)
        .map(|_| {
            let block = |rng: &mut OsRng| -> String {
                (0..4)
                    .map(|_| RECOVERY_ALPHABET[rng.gen_range(0..RECOVERY_ALPHABET.len())] as char)
                    .collect()
            };
            format!("{}-{}", block(&mut rng), block(&mut rng))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_roundtrips_otpauth_uri() {
        let uri = "otpauth://totp/GitHub:alice%40example.com?secret=jbswy3dpehpk3pxp&issuer=GitHub&algorithm=SHA256&digits=8&period=60";
        let config = TotpConfig::from_otpauth_uri(uri).unwrap();
        assert_eq!(config.issuer, "GitHub");
        assert_eq!(config.account, "alice@example.com");
        assert_eq!(config.algorithm, TotpAlgorithm::Sha256);
        assert_eq!(config.digits, 8);
        assert_eq!(config.period, 60);

        let rebuilt = config.to_otpauth_uri().unwrap();
        let reparsed = TotpConfig::from_otpauth_uri(&rebuilt).unwrap();
        assert_eq!(config, reparsed);
    }

    #[test]
    fn applies_uri_defaults_and_accepts_lowercase_secret() {
        let config =
            TotpConfig::from_otpauth_uri("otpauth://totp/Example:alice?secret=jbswy3dpehpk3pxp")
                .unwrap();
        assert_eq!(config.digits, 6);
        assert_eq!(config.period, 30);
        assert_eq!(config.algorithm, TotpAlgorithm::Sha1);
        assert_eq!(config.issuer, "Example");
        assert_eq!(config.account, "alice");
    }

    #[test]
    fn rejects_hotp_and_missing_secret() {
        assert!(TotpConfig::from_otpauth_uri("otpauth://hotp/x?secret=JBSWY3DPEHPK3PXP").is_err());
        assert!(TotpConfig::from_otpauth_uri("otpauth://totp/x?issuer=x").is_err());
        assert!(TotpConfig::from_otpauth_uri("https://example.com").is_err());
    }

    #[test]
    fn generates_documented_recovery_code_shape() {
        let codes = generate_recovery_codes(10);
        assert_eq!(codes.len(), 10);
        assert!(codes
            .iter()
            .all(|code| code.len() == 9 && &code[4..5] == "-"));
        let unique: std::collections::HashSet<_> = codes.iter().collect();
        assert_eq!(unique.len(), codes.len());
    }
}
