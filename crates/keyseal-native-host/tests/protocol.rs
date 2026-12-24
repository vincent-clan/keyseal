use std::io::{Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use keyseal_core::totp::{TotpAlgorithm, TotpConfig};
use keyseal_core::vault::VaultSession;
use keyseal_core::Item;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::Signature;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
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

fn seeded_host(dir: &std::path::Path) -> HostProcess {
    let vault_path = dir.join("vault.keyseal");
    let mut session = VaultSession::create(&vault_path, "master-pass").unwrap();
    let mut github = Item::new_login(
        "GitHub",
        "alice@example.com",
        "gh-secret",
        "https://github.com/login",
        "",
    );
    github.login_mut().unwrap().totp = Some(
        TotpConfig::new(
            "GitHub",
            "alice@example.com",
            "JBSWY3DPEHPK3PXP",
            TotpAlgorithm::Sha1,
            6,
            30,
        )
        .unwrap(),
    );
    session.vault_mut().upsert(github);
    let mut totp_only = Item::new_login("Vault OTP", "alice", "", "https://vault.example", "");
    totp_only.login_mut().unwrap().totp = Some(
        TotpConfig::new(
            "Vault",
            "alice",
            "JBSWY3DPEHPK3PXP",
            TotpAlgorithm::Sha256,
            8,
            60,
        )
        .unwrap(),
    );
    session.vault_mut().upsert(totp_only);
    session.save().unwrap();
    drop(session);

    let mut host = HostProcess::start(dir);
    let unlocked = host.request(1, "unlock", json!({ "master_password": "master-pass" }));
    assert_eq!(unlocked["ok"], true);
    host
}

#[test]
fn totp_methods_return_codes_and_totp_only_entries_are_fillable() {
    let dir = tempdir().unwrap();
    let mut host = seeded_host(dir.path());

    let found = host.request(2, "find", json!({ "url": "https://github.com" }));
    assert_eq!(found["ok"], true);
    let items = found["result"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["has_totp"], true);
    let github_id = items[0]["id"].as_str().unwrap().to_string();

    let get = host.request(3, "get", json!({ "id": github_id }));
    assert_eq!(get["ok"], true);
    assert_eq!(get["result"]["has_password"], true);
    assert_eq!(get["result"]["has_totp"], true);

    let config = TotpConfig::new(
        "GitHub",
        "alice@example.com",
        "JBSWY3DPEHPK3PXP",
        TotpAlgorithm::Sha1,
        6,
        30,
    )
    .unwrap();
    let before = config.code_now().unwrap();
    let totp = host.request(4, "totp", json!({ "id": github_id }));
    let after = config.code_now().unwrap();
    assert_eq!(totp["ok"], true);
    let code = totp["result"]["code"].as_str().unwrap();
    assert_eq!(code.len(), 6);
    assert!(code == before.code || code == after.code);
    assert_eq!(totp["result"]["digits"], 6);
    assert_eq!(totp["result"]["period"], 30);
    let remaining = totp["result"]["remaining"].as_u64().unwrap();
    assert!((1..=30).contains(&remaining));

    let available = host.request(
        5,
        "otp_available",
        json!({ "url": "https://github.com/settings/security" }),
    );
    assert_eq!(available["ok"], true);
    assert_eq!(available["result"]["available"], true);
    assert_eq!(available["result"]["item_id"], github_id);

    let for_url = host.request(
        6,
        "totp_for_url",
        json!({ "url": "https://github.com/sessions/new" }),
    );
    assert_eq!(for_url["ok"], true);
    assert_eq!(for_url["result"]["item_id"], github_id);
    assert_eq!(for_url["result"]["code"].as_str().unwrap().len(), 6);

    let none = host.request(
        7,
        "otp_available",
        json!({ "url": "https://unrelated.example" }),
    );
    assert_eq!(none["result"]["available"], false);

    let vault_find = host.request(8, "find", json!({ "url": "https://vault.example" }));
    let vault_items = vault_find["result"]["items"].as_array().unwrap();
    assert_eq!(vault_items.len(), 1);
    assert_eq!(vault_items[0]["has_totp"], true);
    let vault_id = vault_items[0]["id"].as_str().unwrap().to_string();
    let otp_only_get = host.request(9, "get", json!({ "id": vault_id }));
    assert_eq!(otp_only_get["ok"], true);
    assert_eq!(otp_only_get["result"]["password"], "");
    assert_eq!(otp_only_get["result"]["has_password"], false);
}

#[test]
fn passkey_registration_and_assertion_roundtrip_persists_sign_count() {
    let dir = tempdir().unwrap();
    let vault_path = dir.path().join("vault.keyseal");
    drop(VaultSession::create(&vault_path, "master-pass").unwrap());
    let mut host = HostProcess::start(dir.path());
    let unlocked = host.request(1, "unlock", json!({ "master_password": "master-pass" }));
    assert_eq!(unlocked["ok"], true);

    let create = host.request(
        2,
        "passkey_create",
        json!({
            "rp_id": "example.com",
            "rp_name": "Example",
            "user_name": "alice@example.com",
            "user_display_name": "Alice",
            "user_handle_b64": URL_SAFE_NO_PAD.encode(b"alice-handle"),
        }),
    );
    assert_eq!(create["ok"], true, "{create}");
    let result = &create["result"];
    let credential_id_b64 = result["credential_id_b64"].as_str().unwrap().to_string();
    let auth_data_b64 = result["auth_data_b64"].as_str().unwrap();
    let attestation_b64 = result["attestation_object_b64"].as_str().unwrap();
    let auth_data = URL_SAFE_NO_PAD.decode(auth_data_b64).unwrap();
    assert_eq!(&auth_data[..32], Sha256::digest(b"example.com").as_slice());
    assert_eq!(auth_data[32], 0x45);
    assert_eq!(
        result["user_handle_b64"],
        URL_SAFE_NO_PAD.encode(b"alice-handle")
    );
    let attestation = URL_SAFE_NO_PAD.decode(attestation_b64).unwrap();
    assert_eq!(attestation.first(), Some(&0xa3));
    assert!(attestation.windows(4).any(|w| w == b"none"));

    let list = host.request(3, "passkey_list", json!({ "rp_id": "example.com" }));
    assert_eq!(list["ok"], true);
    let items = list["result"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["user_name"], "alice@example.com");

    let client_data = b"{\"type\":\"webauthn.get\",\"challenge\":\"AA\",\"origin\":\"https://example.com\",\"crossOrigin\":false}";
    let client_data_hash = Sha256::digest(client_data);
    let asserted = host.request(
        4,
        "passkey_assert",
        json!({
            "rp_id": "example.com",
            "credential_id": credential_id_b64,
            "client_data_hash": URL_SAFE_NO_PAD.encode(client_data_hash),
            "user_verified": true,
        }),
    );
    assert_eq!(asserted["ok"], true, "{asserted}");
    let assertion = &asserted["result"];
    assert_eq!(assertion["sign_count"], 1);
    let authenticator_data = URL_SAFE_NO_PAD
        .decode(assertion["authenticator_data_b64"].as_str().unwrap())
        .unwrap();
    assert_eq!(authenticator_data.len(), 37);
    assert_eq!(
        &authenticator_data[..32],
        Sha256::digest(b"example.com").as_slice()
    );
    assert_eq!(authenticator_data[32], 0x05);
    let signature_der = URL_SAFE_NO_PAD
        .decode(assertion["signature_b64"].as_str().unwrap())
        .unwrap();
    let mut message = authenticator_data.clone();
    message.extend_from_slice(&client_data_hash);

    let session = VaultSession::open(&vault_path, "master-pass").unwrap();
    let passkey = session
        .vault()
        .items
        .iter()
        .find_map(|item| item.passkey())
        .expect("created passkey persisted");
    assert_eq!(passkey.sign_count, 1);
    assert!(passkey.last_used_at.is_some());
    let verifying_key = passkey.verifying_key().unwrap();
    let signature = Signature::from_der(&signature_der).unwrap();
    verifying_key.verify(&message, &signature).unwrap();

    let second = host.request(
        5,
        "passkey_assert",
        json!({
            "rp_id": "example.com",
            "client_data_hash": URL_SAFE_NO_PAD.encode(client_data_hash),
            "user_verified": true,
        }),
    );
    assert_eq!(second["ok"], true);
    assert_eq!(second["result"]["sign_count"], 2);

    let duplicate = host.request(
        6,
        "passkey_create",
        json!({
            "rp_id": "example.com",
            "user_name": "alice@example.com",
            "excluded_credential_ids": [credential_id_b64],
        }),
    );
    assert_eq!(duplicate["ok"], false);
    assert_eq!(duplicate["error"]["code"], "credential_exists");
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
