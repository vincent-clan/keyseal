use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::passkey::PasskeyData;
use crate::totp::TotpConfig;

pub const VAULT_SCHEMA_VERSION: u32 = 1;

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Vault {
    pub schema_version: u32,
    pub created_at: i64,
    pub updated_at: i64,
    pub items: Vec<Item>,
    #[serde(default)]
    pub settings: VaultSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultSettings {
    /// 0 disables auto-lock.
    #[serde(default = "default_auto_lock")]
    pub auto_lock_minutes: u32,
    /// 0 keeps copied secrets on the clipboard until replaced.
    #[serde(default = "default_clipboard_clear")]
    pub clipboard_clear_seconds: u32,
}

fn default_auto_lock() -> u32 {
    5
}

fn default_clipboard_clear() -> u32 {
    30
}

impl Default for VaultSettings {
    fn default() -> Self {
        Self {
            auto_lock_minutes: default_auto_lock(),
            clipboard_clear_seconds: default_clipboard_clear(),
        }
    }
}

impl Vault {
    pub fn new() -> Self {
        let now = now_unix();
        Self {
            schema_version: VAULT_SCHEMA_VERSION,
            created_at: now,
            updated_at: now,
            items: Vec::new(),
            settings: VaultSettings::default(),
        }
    }

    pub fn touch(&mut self) {
        self.updated_at = now_unix();
    }

    pub fn get(&self, id: Uuid) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn get_mut(&mut self, id: Uuid) -> Option<&mut Item> {
        self.items.iter_mut().find(|item| item.id == id)
    }

    pub fn upsert(&mut self, item: Item) {
        if let Some(existing) = self.items.iter_mut().find(|entry| entry.id == item.id) {
            *existing = item;
        } else {
            self.items.push(item);
        }
        self.touch();
    }

    pub fn remove(&mut self, id: Uuid) -> Option<Item> {
        let index = self.items.iter().position(|item| item.id == id)?;
        let removed = self.items.remove(index);
        self.touch();
        Some(removed)
    }

    pub fn credential_id_exists(&self, credential_id_b64: &str, ignore: Option<Uuid>) -> bool {
        self.items.iter().any(|item| {
            if Some(item.id) == ignore {
                return false;
            }
            item.passkey()
                .is_some_and(|passkey| passkey.credential_id_b64 == credential_id_b64)
        })
    }

    pub fn totp_count(&self) -> usize {
        self.items.iter().filter(|item| item.has_totp()).count()
    }

    pub fn passkey_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| item.kind() == ItemKind::Passkey)
            .count()
    }

    pub fn login_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| item.kind() == ItemKind::Login)
            .count()
    }

    pub fn note_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| item.kind() == ItemKind::SecureNote)
            .count()
    }

    pub fn favorite_count(&self) -> usize {
        self.items.iter().filter(|item| item.favorite).count()
    }
}

impl Default for Vault {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Login,
    Passkey,
    SecureNote,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: Uuid,
    pub title: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub notes: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub data: ItemData,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "fields", rename_all = "snake_case")]
pub enum ItemData {
    Login(LoginData),
    Passkey(PasskeyData),
    SecureNote(SecureNoteData),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct LoginData {
    #[serde(default)]
    pub username: String,
    /// Empty for TOTP-only entries until the user adds a password.
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub totp: Option<TotpConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct SecureNoteData {
    #[serde(default)]
    pub content: String,
}

impl Item {
    pub fn new_login(
        title: impl Into<String>,
        username: impl Into<String>,
        password: impl Into<String>,
        url: impl Into<String>,
        notes: impl Into<String>,
    ) -> Self {
        let now = now_unix();
        Self {
            id: Uuid::new_v4(),
            title: title.into().trim().to_string(),
            favorite: false,
            notes: notes.into(),
            created_at: now,
            updated_at: now,
            data: ItemData::Login(LoginData {
                username: username.into().trim().to_string(),
                password: password.into(),
                url: url.into().trim().to_string(),
                totp: None,
            }),
        }
    }

    pub fn new_passkey(
        title: impl Into<String>,
        notes: impl Into<String>,
        passkey: PasskeyData,
    ) -> Self {
        let now = now_unix();
        let title = title.into().trim().to_string();
        let title = if title.is_empty() {
            passkey.rp_name.clone()
        } else {
            title
        };
        Self {
            id: Uuid::new_v4(),
            title,
            favorite: false,
            notes: notes.into(),
            created_at: now,
            updated_at: now,
            data: ItemData::Passkey(passkey),
        }
    }

    pub fn new_note(title: impl Into<String>, content: impl Into<String>) -> Self {
        let now = now_unix();
        Self {
            id: Uuid::new_v4(),
            title: title.into().trim().to_string(),
            favorite: false,
            notes: String::new(),
            created_at: now,
            updated_at: now,
            data: ItemData::SecureNote(SecureNoteData {
                content: content.into(),
            }),
        }
    }

    pub fn kind(&self) -> ItemKind {
        match &self.data {
            ItemData::Login(_) => ItemKind::Login,
            ItemData::Passkey(_) => ItemKind::Passkey,
            ItemData::SecureNote(_) => ItemKind::SecureNote,
        }
    }

    pub fn login(&self) -> Option<&LoginData> {
        match &self.data {
            ItemData::Login(login) => Some(login),
            _ => None,
        }
    }

    pub fn login_mut(&mut self) -> Option<&mut LoginData> {
        match &mut self.data {
            ItemData::Login(login) => Some(login),
            _ => None,
        }
    }

    pub fn passkey(&self) -> Option<&PasskeyData> {
        match &self.data {
            ItemData::Passkey(passkey) => Some(passkey),
            _ => None,
        }
    }

    pub fn passkey_mut(&mut self) -> Option<&mut PasskeyData> {
        match &mut self.data {
            ItemData::Passkey(passkey) => Some(passkey),
            _ => None,
        }
    }

    pub fn note(&self) -> Option<&SecureNoteData> {
        match &self.data {
            ItemData::SecureNote(note) => Some(note),
            _ => None,
        }
    }

    pub fn note_mut(&mut self) -> Option<&mut SecureNoteData> {
        match &mut self.data {
            ItemData::SecureNote(note) => Some(note),
            _ => None,
        }
    }

    pub fn has_totp(&self) -> bool {
        self.login().is_some_and(|login| login.totp.is_some())
    }

    pub fn totp(&self) -> Option<&TotpConfig> {
        self.login().and_then(|login| login.totp.as_ref())
    }

    pub fn touch(&mut self) {
        self.updated_at = now_unix();
    }

    /// Case-insensitive search across all user-visible fields (including
    /// issuer/account for TOTP and relying-party metadata for passkeys).
    pub fn matches_query(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let mut haystack = String::new();
        haystack.push_str(&self.title);
        haystack.push(' ');
        haystack.push_str(&self.notes);
        match &self.data {
            ItemData::Login(login) => {
                haystack.push(' ');
                haystack.push_str(&login.username);
                haystack.push(' ');
                haystack.push_str(&login.url);
                if let Some(totp) = &login.totp {
                    haystack.push(' ');
                    haystack.push_str(&totp.issuer);
                    haystack.push(' ');
                    haystack.push_str(&totp.account);
                }
            }
            ItemData::Passkey(passkey) => {
                haystack.push(' ');
                haystack.push_str(&passkey.rp_id);
                haystack.push(' ');
                haystack.push_str(&passkey.rp_name);
                haystack.push(' ');
                haystack.push_str(&passkey.user_name);
                haystack.push(' ');
                haystack.push_str(&passkey.user_display_name);
            }
            ItemData::SecureNote(note) => {
                haystack.push(' ');
                haystack.push_str(&note.content);
            }
        }
        haystack.to_lowercase().contains(&query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_covers_kind_specific_fields() {
        let mut login = Item::new_login(
            "GitHub",
            "alice@example.com",
            "pw",
            "https://github.com",
            "",
        );
        assert!(login.matches_query("github"));
        assert!(login.matches_query("ALICE"));
        login.login_mut().unwrap().totp = Some(
            TotpConfig::new(
                "GitHub",
                "alice",
                "JBSWY3DPEHPK3PXP",
                Default::default(),
                6,
                30,
            )
            .unwrap(),
        );
        assert!(login.matches_query("alice"));
    }
}
