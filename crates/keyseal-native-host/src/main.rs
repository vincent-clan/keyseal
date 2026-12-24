//! Native messaging host used by the Keyseal browser extension.
//!
//! The protocol is Chrome/Edge native messaging: a 4-byte little-endian length
//! prefix followed by a UTF-8 JSON object on stdin/stdout. Secrets are only
//! returned by `get` for the single item being filled; nothing is logged.

use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::time::SystemTime;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use keyseal_core::model::now_unix;
use keyseal_core::passkey::normalize_rp_id;
use keyseal_core::storage;
use keyseal_core::totp::TotpCode;
use keyseal_core::vault::VaultSession;
use keyseal_core::{CoreError, Item, ItemData, PasskeyData, Vault};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use url::Url;
use uuid::Uuid;
use zeroize::Zeroizing;

const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Deserialize)]
struct Request {
    #[serde(default)]
    id: u64,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct Response {
    id: u64,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ApiError>,
}

#[derive(Debug, Serialize)]
struct ApiError {
    code: &'static str,
    message: String,
}

impl Response {
    fn ok(id: u64, result: Value) -> Self {
        Self {
            id,
            ok: true,
            result: Some(result),
            error: None,
        }
    }

    fn err(id: u64, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            id,
            ok: false,
            result: None,
            error: Some(ApiError {
                code,
                message: message.into(),
            }),
        }
    }
}

struct Unlocked {
    session: VaultSession,
    password: Zeroizing<String>,
    mtime: Option<SystemTime>,
}

struct Host {
    vault_path: PathBuf,
    unlocked: Option<Unlocked>,
}

struct LoginSummary {
    item: Item,
    score: u8,
}

fn main() {
    let vault_path = resolve_vault_path();
    let mut host = Host {
        vault_path,
        unlocked: None,
    };

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut input = stdin.lock();
    let mut output = stdout.lock();

    loop {
        let body = match read_frame(&mut input) {
            Ok(Some(body)) => body,
            Ok(None) => break,
            Err(err) => {
                let response = Response::err(0, "io", err.to_string());
                let _ = write_frame(&mut output, &response);
                break;
            }
        };
        let request: Request = match serde_json::from_slice(&body) {
            Ok(request) => request,
            Err(err) => {
                let response = Response::err(0, "invalid_request", err.to_string());
                if write_frame(&mut output, &response).is_err() {
                    break;
                }
                continue;
            }
        };
        let response = host.handle(request);
        if write_frame(&mut output, &response).is_err() {
            break;
        }
    }
}

impl Host {
    fn handle(&mut self, request: Request) -> Response {
        let id = request.id;
        match request.method.as_str() {
            "ping" => Response::ok(id, json!("pong")),
            "status" => Response::ok(
                id,
                json!({
                    "locked": self.unlocked.is_none(),
                    "vault_path": self.vault_path.display().to_string(),
                    "vault_exists": self.vault_path.is_file(),
                }),
            ),
            "unlock" => self.handle_unlock(id, &request.params),
            "lock" => {
                self.unlocked = None;
                Response::ok(id, json!({ "locked": true }))
            }
            "find" => self.handle_find(id, &request.params),
            "get" => self.handle_get(id, &request.params),
            "totp" => self.handle_totp(id, &request.params),
            "totp_for_url" => self.handle_totp_for_url(id, &request.params),
            "otp_available" => self.handle_otp_available(id, &request.params),
            "passkey_list" => self.handle_passkey_list(id, &request.params),
            "passkey_create" => self.handle_passkey_create(id, &request.params),
            "passkey_assert" => self.handle_passkey_assert(id, &request.params),
            _ => Response::err(id, "unknown_method", "未知请求方法"),
        }
    }

    fn handle_unlock(&mut self, id: u64, params: &Value) -> Response {
        let Some(password) = params.get("master_password").and_then(Value::as_str) else {
            return Response::err(id, "invalid_params", "缺少主密码");
        };
        if !self.vault_path.is_file() {
            return Response::err(
                id,
                "vault_not_found",
                format!("找不到保险库：{}", self.vault_path.display()),
            );
        }
        let password = Zeroizing::new(password.to_string());
        match VaultSession::open(&self.vault_path, &password) {
            Ok(session) => {
                let mtime = file_mtime(&self.vault_path);
                let login_count = session
                    .vault()
                    .items
                    .iter()
                    .filter(|item| is_fillable_login(item))
                    .count();
                self.unlocked = Some(Unlocked {
                    session,
                    password,
                    mtime,
                });
                Response::ok(
                    id,
                    json!({
                        "locked": false,
                        "login_count": login_count,
                    }),
                )
            }
            Err(CoreError::InvalidPassword | CoreError::InvalidPasswordOrCorrupt) => {
                Response::err(id, "invalid_password", "主密码不正确，或保险库文件已损坏")
            }
            Err(err) => Response::err(id, "unlock_failed", err.to_string()),
        }
    }

    fn refresh(&mut self) -> Result<(), Response> {
        let Some(unlocked) = self.unlocked.as_mut() else {
            return Err(Response::err(0, "locked", "保险库已锁定，请先输入主密码"));
        };
        let mtime = file_mtime(&self.vault_path);
        if mtime == unlocked.mtime {
            return Ok(());
        }
        match VaultSession::open(&self.vault_path, &unlocked.password) {
            Ok(session) => {
                unlocked.session = session;
                unlocked.mtime = mtime;
                Ok(())
            }
            Err(CoreError::InvalidPassword | CoreError::InvalidPasswordOrCorrupt) => {
                self.unlocked = None;
                Err(Response::err(0, "locked", "保险库主密码已变更，请重新解锁"))
            }
            Err(err) => {
                self.unlocked = None;
                Err(Response::err(
                    0,
                    "locked",
                    format!("重新读取保险库失败：{err}"),
                ))
            }
        }
    }

    fn handle_find(&mut self, id: u64, params: &Value) -> Response {
        if let Err(mut err) = self.refresh() {
            err.id = id;
            return err;
        }
        let Some(unlocked) = self.unlocked.as_ref() else {
            return Response::err(id, "locked", "保险库已锁定，请先输入主密码");
        };
        let page_url = params.get("url").and_then(Value::as_str).unwrap_or("");
        let query = params.get("query").and_then(Value::as_str).unwrap_or("");
        let query = query.trim();
        let page_host = page_host(page_url);
        let filter_by_url = query.is_empty() && page_host.is_some();

        let mut matches: Vec<LoginSummary> = unlocked
            .session
            .vault()
            .items
            .iter()
            .filter(|item| is_fillable_login(item))
            .filter_map(|item| {
                let login = item.login()?;
                let url_match = page_host
                    .as_deref()
                    .zip(entry_host(&login.url))
                    .is_some_and(|(page, entry)| hosts_match(page, &entry));
                if !query.is_empty() {
                    if !item.matches_query(query) {
                        return None;
                    }
                } else if filter_by_url && !url_match {
                    return None;
                }
                let score = if url_match {
                    2
                } else if !query.is_empty() {
                    1
                } else {
                    0
                };
                Some(LoginSummary {
                    item: item.clone(),
                    score,
                })
            })
            .collect();

        matches.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| b.item.favorite.cmp(&a.item.favorite))
                .then_with(|| {
                    a.item
                        .title
                        .to_lowercase()
                        .cmp(&b.item.title.to_lowercase())
                })
                .then_with(|| a.item.id.cmp(&b.item.id))
        });

        let items: Vec<Value> = matches
            .iter()
            .take(100)
            .map(|summary| {
                let login = summary.item.login().expect("filtered login");
                json!({
                    "id": summary.item.id.to_string(),
                    "title": summary.item.title,
                    "username": login.username,
                    "url": login.url,
                    "has_password": !login.password.is_empty(),
                    "has_totp": login.totp.is_some(),
                    "favorite": summary.item.favorite,
                    "url_matched": summary.score == 2,
                })
            })
            .collect();
        Response::ok(
            id,
            json!({
                "locked": false,
                "filtered_by_url": filter_by_url,
                "items": items,
            }),
        )
    }

    fn handle_get(&mut self, id: u64, params: &Value) -> Response {
        if let Err(mut err) = self.refresh() {
            err.id = id;
            return err;
        }
        let Some(item_id) = params
            .get("id")
            .and_then(Value::as_str)
            .and_then(|raw| Uuid::parse_str(raw).ok())
        else {
            return Response::err(id, "invalid_params", "条目 ID 无效");
        };
        let Some(unlocked) = self.unlocked.as_ref() else {
            return Response::err(id, "locked", "保险库已锁定，请先输入主密码");
        };
        let Some(item) = unlocked.session.vault().get(item_id) else {
            return Response::err(id, "not_found", "条目不存在");
        };
        let Some(login) = item.login() else {
            return Response::err(id, "not_a_login", "该条目不是密码条目");
        };
        if login.password.is_empty() && login.totp.is_none() {
            return Response::err(id, "empty_password", "该条目没有保存密码或验证码");
        }
        Response::ok(
            id,
            json!({
                "id": item.id.to_string(),
                "title": item.title,
                "username": login.username,
                "password": login.password,
                "url": login.url,
                "has_password": !login.password.is_empty(),
                "has_totp": login.totp.is_some(),
            }),
        )
    }

    fn handle_totp(&mut self, id: u64, params: &Value) -> Response {
        if let Err(mut err) = self.refresh() {
            err.id = id;
            return err;
        }
        let Some(item_id) = params
            .get("id")
            .and_then(Value::as_str)
            .and_then(|raw| Uuid::parse_str(raw).ok())
        else {
            return Response::err(id, "invalid_params", "条目 ID 无效");
        };
        let Some(unlocked) = self.unlocked.as_ref() else {
            return Response::err(id, "locked", "保险库已锁定，请先输入主密码");
        };
        let Some(item) = unlocked.session.vault().get(item_id) else {
            return Response::err(id, "not_found", "条目不存在");
        };
        let Some(config) = item.totp() else {
            return Response::err(id, "no_totp", "该条目没有配置验证码");
        };
        match config.code_now() {
            Ok(code) => Response::ok(id, totp_response(item, config, &code)),
            Err(err) => Response::err(id, "totp_failed", err.to_string()),
        }
    }

    fn handle_totp_for_url(&mut self, id: u64, params: &Value) -> Response {
        if let Err(mut err) = self.refresh() {
            err.id = id;
            return err;
        }
        let Some(unlocked) = self.unlocked.as_ref() else {
            return Response::err(id, "locked", "保险库已锁定，请先输入主密码");
        };
        let page_url = params.get("url").and_then(Value::as_str).unwrap_or("");
        let Some(item) = find_url_totp(unlocked.session.vault(), page_url) else {
            return Response::err(id, "not_found", "当前网站没有匹配的验证码");
        };
        let Some(config) = item.totp() else {
            return Response::err(id, "no_totp", "该条目没有配置验证码");
        };
        match config.code_now() {
            Ok(code) => Response::ok(id, totp_response(item, config, &code)),
            Err(err) => Response::err(id, "totp_failed", err.to_string()),
        }
    }

    fn handle_otp_available(&mut self, id: u64, params: &Value) -> Response {
        if self.unlocked.is_none() {
            return Response::ok(id, json!({ "locked": true, "available": false }));
        }
        if let Err(mut err) = self.refresh() {
            err.id = id;
            return err;
        }
        let Some(unlocked) = self.unlocked.as_ref() else {
            return Response::ok(id, json!({ "locked": true, "available": false }));
        };
        let page_url = params.get("url").and_then(Value::as_str).unwrap_or("");
        match find_url_totp(unlocked.session.vault(), page_url) {
            Some(item) => Response::ok(
                id,
                json!({
                    "locked": false,
                    "available": true,
                    "item_id": item.id.to_string(),
                    "title": item.title,
                    "issuer": item.totp().map(|t| t.issuer.clone()).unwrap_or_default(),
                    "account": item.totp().map(|t| t.account.clone()).unwrap_or_default(),
                }),
            ),
            None => Response::ok(id, json!({ "locked": false, "available": false })),
        }
    }

    fn handle_passkey_list(&mut self, id: u64, params: &Value) -> Response {
        if let Err(mut err) = self.refresh() {
            err.id = id;
            return err;
        }
        let Some(rp_raw) = params.get("rp_id").and_then(Value::as_str) else {
            return Response::err(id, "invalid_params", "缺少 rp_id");
        };
        let rp_id = match normalize_rp_id(rp_raw) {
            Ok(value) => value,
            Err(err) => return Response::err(id, "invalid_params", err.to_string()),
        };
        let Some(unlocked) = self.unlocked.as_ref() else {
            return Response::err(id, "locked", "保险库已锁定，请先输入主密码");
        };
        let mut passkeys: Vec<&Item> = unlocked
            .session
            .vault()
            .items
            .iter()
            .filter(|item| item.passkey().is_some_and(|p| p.rp_id == rp_id))
            .collect();
        passkeys.sort_by(|a, b| {
            b.favorite
                .cmp(&a.favorite)
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                .then_with(|| a.id.cmp(&b.id))
        });
        let items: Vec<Value> = passkeys
            .iter()
            .filter_map(|item| {
                let passkey = item.passkey()?;
                Some(json!({
                    "id": item.id.to_string(),
                    "title": item.title,
                    "rp_id": passkey.rp_id,
                    "rp_name": passkey.rp_name,
                    "user_name": passkey.user_name,
                    "user_display_name": passkey.user_display_name,
                    "credential_id_b64": passkey.credential_id_b64,
                    "last_used_at": passkey.last_used_at,
                }))
            })
            .collect();
        Response::ok(id, json!({ "rp_id": rp_id, "items": items }))
    }

    fn handle_passkey_create(&mut self, id: u64, params: &Value) -> Response {
        if let Err(mut err) = self.refresh() {
            err.id = id;
            return err;
        }
        let Some(rp_raw) = params.get("rp_id").and_then(Value::as_str) else {
            return Response::err(id, "invalid_params", "缺少 rp_id");
        };
        let rp_id = match normalize_rp_id(rp_raw) {
            Ok(value) => value,
            Err(err) => return Response::err(id, "invalid_params", err.to_string()),
        };
        let rp_name = params
            .get("rp_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let user_name = params
            .get("user_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let user_name = if user_name.is_empty() {
            "passkey"
        } else {
            user_name
        };
        let user_display_name = params
            .get("user_display_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();

        let excluded: Vec<&str> = params
            .get("excluded_credential_ids")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .filter(|value| !value.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let vault_path = self.vault_path.clone();
        let Some(unlocked) = self.unlocked.as_mut() else {
            return Response::err(id, "locked", "保险库已锁定，请先输入主密码");
        };
        if excluded.iter().any(|credential_id| {
            unlocked
                .session
                .vault()
                .credential_id_exists(credential_id, None)
        }) {
            return Response::err(id, "credential_exists", "该账号已经保存过通行密钥");
        }

        let mut passkey =
            match PasskeyData::generate(&rp_id, rp_name, user_name, user_display_name, true, false)
            {
                Ok(passkey) => passkey,
                Err(err) => return Response::err(id, "passkey_failed", err.to_string()),
            };
        if let Some(handle_raw) = params.get("user_handle_b64").and_then(Value::as_str) {
            match URL_SAFE_NO_PAD.decode(handle_raw) {
                Ok(handle) if !handle.is_empty() && handle.len() <= 64 => {
                    passkey.user_handle_b64 = URL_SAFE_NO_PAD.encode(handle);
                }
                Ok(_) => {
                    return Response::err(id, "invalid_params", "user handle 长度无效");
                }
                Err(_) => {
                    return Response::err(id, "invalid_params", "user handle 不是有效的 Base64url");
                }
            }
        }
        if let Err(err) = passkey.validate() {
            return Response::err(id, "invalid_params", err.to_string());
        }
        let attestation = match passkey.registration_attestation(true) {
            Ok(attestation) => attestation,
            Err(err) => return Response::err(id, "passkey_failed", err.to_string()),
        };
        let spki = match passkey.public_key_spki() {
            Ok(spki) => spki,
            Err(err) => return Response::err(id, "passkey_failed", err.to_string()),
        };
        let title = params
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .unwrap_or(&passkey.rp_name);
        let item = Item::new_passkey(title, "", passkey.clone());
        let item_id = item.id;
        let result = json!({
            "id": item_id.to_string(),
            "title": item.title,
            "rp_id": passkey.rp_id,
            "credential_id_b64": passkey.credential_id_b64,
            "user_handle_b64": passkey.user_handle_b64,
            "public_key_spki_b64": URL_SAFE_NO_PAD.encode(&spki),
            "auth_data_b64": URL_SAFE_NO_PAD.encode(&attestation.auth_data),
            "attestation_object_b64": URL_SAFE_NO_PAD.encode(&attestation.attestation_object),
        });
        unlocked.session.vault_mut().upsert(item);
        if let Err(err) = unlocked.session.save() {
            unlocked.session.vault_mut().remove(item_id);
            return Response::err(id, "save_failed", err.to_string());
        }
        unlocked.mtime = file_mtime(&vault_path);
        Response::ok(id, result)
    }

    fn handle_passkey_assert(&mut self, id: u64, params: &Value) -> Response {
        if let Err(mut err) = self.refresh() {
            err.id = id;
            return err;
        }
        let Some(rp_raw) = params.get("rp_id").and_then(Value::as_str) else {
            return Response::err(id, "invalid_params", "缺少 rp_id");
        };
        let rp_id = match normalize_rp_id(rp_raw) {
            Ok(value) => value,
            Err(err) => return Response::err(id, "invalid_params", err.to_string()),
        };
        let Some(hash_raw) = params.get("client_data_hash").and_then(Value::as_str) else {
            return Response::err(id, "invalid_params", "缺少 client_data_hash");
        };
        let hash_bytes = match URL_SAFE_NO_PAD.decode(hash_raw) {
            Ok(bytes) if bytes.len() == 32 => bytes,
            _ => {
                return Response::err(id, "invalid_params", "client_data_hash 必须是 32 字节");
            }
        };
        let mut client_data_hash = [0u8; 32];
        client_data_hash.copy_from_slice(&hash_bytes);
        let user_verified = params
            .get("user_verified")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let credential_id = params
            .get("credential_id")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty());

        let vault_path = self.vault_path.clone();
        let Some(unlocked) = self.unlocked.as_mut() else {
            return Response::err(id, "locked", "保险库已锁定，请先输入主密码");
        };
        let found = unlocked
            .session
            .vault()
            .items
            .iter()
            .enumerate()
            .find_map(|(index, item)| {
                let passkey = item.passkey()?;
                if passkey.rp_id != rp_id {
                    return None;
                }
                if let Some(wanted) = credential_id {
                    if passkey.credential_id_b64 != wanted {
                        return None;
                    }
                }
                Some((index, passkey.clone()))
            });
        let Some((index, passkey)) = found else {
            return Response::err(id, "not_found", "当前网站没有匹配的 Keyseal 通行密钥");
        };
        let new_count = passkey.sign_count.saturating_add(1);
        let assertion = match passkey.sign_assertion(&client_data_hash, user_verified, new_count) {
            Ok(assertion) => assertion,
            Err(err) => return Response::err(id, "passkey_failed", err.to_string()),
        };
        {
            let vault = unlocked.session.vault_mut();
            if let Some(item) = vault.items.get_mut(index) {
                if let Some(passkey) = item.passkey_mut() {
                    passkey.sign_count = new_count;
                    passkey.last_used_at = Some(now_unix());
                }
                item.touch();
            }
        }
        if let Err(err) = unlocked.session.save() {
            return Response::err(id, "save_failed", err.to_string());
        }
        unlocked.mtime = file_mtime(&vault_path);
        Response::ok(
            id,
            json!({
                "credential_id_b64": passkey.credential_id_b64,
                "user_handle_b64": passkey.user_handle_b64,
                "authenticator_data_b64": URL_SAFE_NO_PAD.encode(&assertion.authenticator_data),
                "signature_b64": URL_SAFE_NO_PAD.encode(&assertion.signature_der),
                "sign_count": new_count,
            }),
        )
    }
}

fn totp_response(item: &Item, config: &keyseal_core::TotpConfig, code: &TotpCode) -> Value {
    json!({
        "item_id": item.id.to_string(),
        "title": item.title,
        "issuer": config.issuer,
        "account": config.account,
        "code": code.code,
        "pretty": code.pretty(),
        "remaining": code.remaining,
        "period": code.period,
        "digits": config.digits,
    })
}

fn find_url_totp<'a>(vault: &'a Vault, page_url: &str) -> Option<&'a Item> {
    let page = page_host(page_url)?;
    let mut matches: Vec<(u8, &Item)> = vault
        .items
        .iter()
        .filter(|item| item.totp().is_some())
        .filter_map(|item| {
            let login = item.login()?;
            let entry = entry_host(&login.url)?;
            if !hosts_match(&page, &entry) {
                return None;
            }
            let score = if page == entry { 2 } else { 1 };
            Some((score, item))
        })
        .collect();
    matches.sort_by(|(a_score, a), (b_score, b)| {
        b_score
            .cmp(a_score)
            .then_with(|| b.favorite.cmp(&a.favorite))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
    matches.into_iter().next().map(|(_, item)| item)
}

fn resolve_vault_path() -> PathBuf {
    if let Some(path) = std::env::var_os("KEYSEAL_VAULT_PATH") {
        if !path.is_empty() {
            return PathBuf::from(path);
        }
    }
    storage::default_vault_path()
}

fn file_mtime(path: &PathBuf) -> Option<SystemTime> {
    fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

fn is_fillable_login(item: &Item) -> bool {
    match &item.data {
        ItemData::Login(login) => !login.password.is_empty() || login.totp.is_some(),
        _ => false,
    }
}

fn page_host(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?.to_lowercase();
    Some(host.trim_start_matches("www.").to_string())
}

fn entry_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = Url::parse(trimmed)
        .ok()
        .or_else(|| Url::parse(&format!("https://{}", trimmed.trim_start_matches('/'))).ok())?;
    let host = parsed.host_str()?.to_lowercase();
    Some(host.trim_start_matches("www.").to_string())
}

fn hosts_match(page: &str, entry: &str) -> bool {
    page == entry || page.ends_with(&format!(".{entry}")) || entry.ends_with(&format!(".{page}"))
}

fn read_frame(reader: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(err) => return Err(err),
    }
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 {
        return Ok(Some(Vec::new()));
    }
    if len > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "native message exceeds 1 MiB",
        ));
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    Ok(Some(body))
}

fn write_frame(writer: &mut impl Write, response: &Response) -> io::Result<()> {
    let bytes = serde_json::to_vec(response)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let len = u32::try_from(bytes.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "response too large"))?;
    writer.write_all(&len.to_le_bytes())?;
    writer.write_all(&bytes)?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_matching_respects_host_boundaries() {
        assert!(hosts_match("github.com", "github.com"));
        assert!(hosts_match("login.github.com", "github.com"));
        assert!(hosts_match("github.com", "login.github.com"));
        assert!(!hosts_match("evilgithub.com", "github.com"));
        assert!(!hosts_match("github.com.evil.test", "github.com"));
    }

    #[test]
    fn page_host_accepts_http_urls_only() {
        assert_eq!(
            page_host("https://www.GitHub.com/login").as_deref(),
            Some("github.com")
        );
        assert_eq!(page_host("chrome://extensions"), None);
        assert_eq!(page_host("not a url"), None);
    }

    #[test]
    fn entry_host_accepts_bare_domains() {
        assert_eq!(
            entry_host("github.com/login").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            entry_host("https://accounts.example.com").as_deref(),
            Some("accounts.example.com")
        );
        assert_eq!(entry_host(""), None);
    }
}
