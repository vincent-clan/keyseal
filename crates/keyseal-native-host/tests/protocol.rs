use std::io::{Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use keyseal_core::vault::VaultSession;
use keyseal_core::Item;
use serde_json::{json, Value};
use tempfile::tempdir;

struct HostProcess {
    child: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
}

impl HostProcess {
    fn start(data_dir: &std::path::Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_keyseal-native-host"))
            .env("KEYSEAL_DATA_DIR", data_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn native host");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        let body =
            serde_json::to_vec(&json!({ "id": id, "method": method, "params": params })).unwrap();
        self.stdin
            .write_all(&(body.len() as u32).to_le_bytes())
            .unwrap();
        self.stdin.write_all(&body).unwrap();
        self.stdin.flush().unwrap();

        let mut len = [0u8; 4];
        self.stdout.read_exact(&mut len).unwrap();
        let mut response = vec![0u8; u32::from_le_bytes(len) as usize];
        self.stdout.read_exact(&mut response).unwrap();
        serde_json::from_slice(&response).unwrap()
    }
}

impl Drop for HostProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn unlock_find_get_and_lock_roundtrip() {
    let dir = tempdir().unwrap();
    let vault_path = dir.path().join("vault.keyseal");
    let mut session = VaultSession::create(&vault_path, "correct horse").unwrap();
    let github = Item::new_login(
        "GitHub",
        "alice@example.com",
        "gh-secret",
        "https://github.com/login",
        "",
    );
    let example = Item::new_login(
        "Example",
        "alice@example.com",
        "example-secret",
        "https://example.com",
        "",
    );
    let github_id = github.id.to_string();
    session.vault_mut().upsert(github);
    session.vault_mut().upsert(example);
    session.save().unwrap();
    drop(session);

    let mut host = HostProcess::start(dir.path());

    let status = host.request(1, "status", json!({}));
    assert_eq!(status["ok"], true);
    assert_eq!(status["result"]["locked"], true);
    assert_eq!(status["result"]["vault_exists"], true);

    let locked = host.request(2, "find", json!({ "url": "https://github.com" }));
    assert_eq!(locked["ok"], false);
    assert_eq!(locked["error"]["code"], "locked");

    let wrong = host.request(3, "unlock", json!({ "master_password": "wrong password" }));
    assert_eq!(wrong["ok"], false);
    assert_eq!(wrong["error"]["code"], "invalid_password");

    let unlocked = host.request(4, "unlock", json!({ "master_password": "correct horse" }));
    assert_eq!(unlocked["ok"], true);
    assert_eq!(unlocked["result"]["locked"], false);
    assert_eq!(unlocked["result"]["login_count"], 2);

    let found = host.request(5, "find", json!({ "url": "https://github.com/session" }));
    assert_eq!(found["ok"], true);
    assert_eq!(found["result"]["filtered_by_url"], true);
    let items = found["result"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["title"], "GitHub");
    assert_eq!(items[0]["url_matched"], true);
    assert!(items[0].get("password").is_none());

    let searched = host.request(6, "find", json!({ "query": "alice" }));
    let searched_items = searched["result"]["items"].as_array().unwrap();
    assert_eq!(searched_items.len(), 2);

    let get = host.request(7, "get", json!({ "id": github_id }));
    assert_eq!(get["ok"], true);
    assert_eq!(get["result"]["username"], "alice@example.com");
    assert_eq!(get["result"]["password"], "gh-secret");

    let locked_again = host.request(8, "lock", json!({}));
    assert_eq!(locked_again["result"]["locked"], true);
    let after_lock = host.request(9, "get", json!({ "id": github_id }));
    assert_eq!(after_lock["ok"], false);
    assert_eq!(after_lock["error"]["code"], "locked");
}

#[test]
fn refresh_picks_up_vault_changes_and_locks_when_deleted() {
    let dir = tempdir().unwrap();
    let vault_path = dir.path().join("vault.keyseal");
    let mut session = VaultSession::create(&vault_path, "master-pass").unwrap();
    let first = Item::new_login("First", "alice", "pw1", "https://first.example", "");
    session.vault_mut().upsert(first);
    session.save().unwrap();
    drop(session);

    let mut host = HostProcess::start(dir.path());
    let unlocked = host.request(1, "unlock", json!({ "master_password": "master-pass" }));
    assert_eq!(unlocked["ok"], true);
    let before = host.request(2, "find", json!({ "query": "first" }));
    assert_eq!(before["result"]["items"].as_array().unwrap().len(), 1);

    // The desktop app edits the same vault while the host is unlocked.
    let mut session = VaultSession::open(&vault_path, "master-pass").unwrap();
    let second = Item::new_login("Second", "bob", "pw2", "https://second.example", "");
    session.vault_mut().upsert(second);
    session.save().unwrap();
    drop(session);
    // Vault writes are atomic replaces; ensure a different mtime on coarse
    // filesystems.
    std::thread::sleep(std::time::Duration::from_millis(20));

    let after = host.request(3, "find", json!({ "query": "second" }));
    assert_eq!(after["ok"], true);
    assert_eq!(after["result"]["items"].as_array().unwrap().len(), 1);

    std::fs::remove_file(&vault_path).unwrap();
    let missing = host.request(4, "find", json!({ "query": "second" }));
    assert_eq!(missing["ok"], false);
    assert_eq!(missing["error"]["code"], "locked");
}
