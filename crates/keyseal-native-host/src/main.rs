//! Native messaging host used by the Keyseal browser extension.
//!
//! The protocol is Chrome/Edge native messaging: a 4-byte little-endian length
//! prefix followed by a UTF-8 JSON object on stdin/stdout. Secrets are only
//! returned by `get` for the single item being filled; nothing is logged.

use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::time::SystemTime;

use keyseal_core::storage;
use keyseal_core::vault::VaultSession;
use keyseal_core::{CoreError, Item, ItemData};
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
        if login.password.is_empty() {
            return Response::err(id, "empty_password", "该条目没有保存密码");
        }
        Response::ok(
            id,
            json!({
                "id": item.id.to_string(),
                "title": item.title,
                "username": login.username,
                "password": login.password,
                "url": login.url,
            }),
        )
    }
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
        ItemData::Login(login) => !login.password.is_empty(),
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
