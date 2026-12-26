use std::fs;

use keyseal_core::passkey::PasskeyData;
use keyseal_core::vault::VaultSession;
use keyseal_core::{CoreError, Item, ItemKind, TotpAlgorithm, TotpConfig};
use tempfile::{tempdir, TempDir};

const MASTER: &str = "correct horse battery staple";

fn sample_vault() -> (TempDir, VaultSession) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("vault.keyseal");
    let session = VaultSession::create(&path, MASTER).unwrap();
    (dir, session)
}

#[test]
fn create_save_reopen_roundtrip() {
    let (_dir, mut session) = sample_vault();

    let mut login = Item::new_login(
        "GitHub",
        "alice@example.com",
        "s3cr3t!Passw0rd",
        "https://github.com",
        "work account",
    );
    login.favorite = true;
    let mut totp = TotpConfig::new(
        "GitHub",
        "alice@example.com",
        "JBSWY3DPEHPK3PXP",
        TotpAlgorithm::Sha1,
        6,
        30,
    )
    .unwrap();
    totp.recovery_codes = vec!["ABCD-EFGH".into(), "1234-5678".into()];
    login.login_mut().unwrap().totp = Some(totp);

    let passkey = PasskeyData::generate(
        "example.com",
        "Example",
        "alice@example.com",
        "Alice",
        true,
        true,
    )
    .unwrap();
    let passkey_item = Item::new_passkey("Example Passkey", "primary", passkey.clone());
    let note = Item::new_note("Recovery plan", "Keep this offline.");

    let login_id = login.id;
    let passkey_id = passkey_item.id;
    let note_id = note.id;
    session.vault_mut().upsert(login);
    session.vault_mut().upsert(passkey_item);
    session.vault_mut().upsert(note);
    session.vault_mut().settings.auto_lock_minutes = 15;
    session.vault_mut().settings.clipboard_clear_seconds = 45;
    session.save().unwrap();

    // The plaintext must never appear in the encrypted file.
    let raw = fs::read_to_string(session.path()).unwrap();
    assert!(!raw.contains("s3cr3t!Passw0rd"));
    assert!(!raw.contains("Keep this offline"));
    assert!(!raw.contains("JBSWY3DPEHPK3PXP"));
    assert!(raw.contains("xchacha20poly1305"));
    assert!(!raw.contains(&passkey.private_key_b64));

    let path = session.path().to_path_buf();
    drop(session);

    // Wrong password fails, correct password restores everything.
    match VaultSession::open(&path, "wrong password") {
        Err(CoreError::InvalidPasswordOrCorrupt) => {}
        other => panic!("expected InvalidPasswordOrCorrupt, got {other:?}"),
    }
    let reopened = VaultSession::open(&path, MASTER).unwrap();
    let vault = reopened.vault();
    assert_eq!(vault.items.len(), 3);
    assert_eq!(vault.settings.auto_lock_minutes, 15);
    assert_eq!(vault.settings.clipboard_clear_seconds, 45);

    let login = vault.get(login_id).unwrap();
    assert_eq!(login.kind(), ItemKind::Login);
    assert!(login.favorite);
    assert_eq!(login.login().unwrap().password, "s3cr3t!Passw0rd");
    assert_eq!(
        login.totp().unwrap().recovery_codes,
        vec!["ABCD-EFGH".to_string(), "1234-5678".to_string()]
    );

    let stored_passkey = vault.get(passkey_id).unwrap().passkey().unwrap();
    assert_eq!(stored_passkey, &passkey);
    assert_eq!(
        vault.get(note_id).unwrap().note().unwrap().content,
        "Keep this offline."
    );
    assert_eq!(vault.totp_count(), 1);
    assert_eq!(vault.passkey_count(), 1);
    assert_eq!(vault.login_count(), 1);
    assert_eq!(vault.note_count(), 1);
}

#[test]
fn refuses_to_overwrite_existing_vault() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("vault.keyseal");
    let _session = VaultSession::create(&path, MASTER).unwrap();
    match VaultSession::create(&path, MASTER) {
        Err(CoreError::VaultExists(existing)) => assert_eq!(existing, path),
        other => panic!("expected VaultExists, got {other:?}"),
    }
}

#[test]
fn change_master_password_reencrypts_and_preserves_data() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("vault.keyseal");
    let mut session = VaultSession::create(&path, MASTER).unwrap();
    session.vault_mut().upsert(Item::new_login(
        "Mail",
        "alice",
        "pw",
        "https://mail.example",
        "",
    ));
    session.save().unwrap();

    // Wrong current password leaves the file and session usable with old password.
    assert!(matches!(
        session.change_master_password("not the password", "a brand new master password"),
        Err(CoreError::InvalidPassword)
    ));
    assert!(session.verify_master_password(MASTER).unwrap());

    // New password must satisfy policy.
    assert!(session.change_master_password(MASTER, "short").is_err());

    session
        .change_master_password(MASTER, "a brand new master password")
        .unwrap();
    session.save().unwrap();
    drop(session);

    assert!(VaultSession::open(&path, MASTER).is_err());
    let reopened = VaultSession::open(&path, "a brand new master password").unwrap();
    assert_eq!(reopened.vault().items.len(), 1);
    assert_eq!(reopened.vault().items[0].title, "Mail");
}

#[test]
fn tampered_ciphertext_is_rejected() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("vault.keyseal");
    let session = VaultSession::create(&path, MASTER).unwrap();
    drop(session);

    let mut file: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let ciphertext = file["ciphertext"].as_str().unwrap().to_string();
    let mut bytes = ciphertext.into_bytes();
    // Flip the first base64 character to a different valid character.
    bytes[0] = if bytes[0] == b'A' { b'B' } else { b'A' };
    file["ciphertext"] = serde_json::Value::String(String::from_utf8(bytes).unwrap());
    fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();

    assert!(matches!(
        VaultSession::open(&path, MASTER),
        Err(CoreError::InvalidPasswordOrCorrupt)
    ));
}

#[test]
fn export_vault_file_is_independently_openable() {
    let dir = tempdir().unwrap();
    let source = dir.path().join("vault.keyseal");
    let backup = dir.path().join("backups").join("vault-backup.keyseal");
    let mut session = VaultSession::create(&source, MASTER).unwrap();
    session
        .vault_mut()
        .upsert(Item::new_note("Note", "backup content"));
    session.export_vault_file(&backup).unwrap();
    let reopened = VaultSession::open(&backup, MASTER).unwrap();
    assert_eq!(
        reopened.vault().items[0].note().unwrap().content,
        "backup content"
    );
}

#[test]
fn import_vault_file_keeps_same_password_and_replaces_target() {
    let dir = tempdir().unwrap();
    let source = dir.path().join("source.keyseal");
    let exported = dir.path().join("transfer.keyseal");
    let target = dir.path().join("target.keyseal");

    let mut session = VaultSession::create(&source, MASTER).unwrap();
    session
        .vault_mut()
        .upsert(Item::new_note("Imported note", "portable secret"));
    session.export_vault_file(&exported).unwrap();

    let existing = VaultSession::create(&target, "another master password").unwrap();
    drop(existing);

    keyseal_core::import_vault_file(&exported, &target).unwrap();
    let reopened = VaultSession::open(&target, MASTER).unwrap();
    assert_eq!(
        reopened.vault().items[0].note().unwrap().content,
        "portable secret"
    );
    assert!(VaultSession::open(&target, "another master password").is_err());
}

#[test]
fn import_vault_file_rejects_invalid_file_and_same_path() {
    let dir = tempdir().unwrap();
    let invalid = dir.path().join("not-a-vault.keyseal");
    let target = dir.path().join("target.keyseal");
    fs::write(&invalid, b"{\"hello\":\"world\"}").unwrap();
    assert!(keyseal_core::validate_vault_file(&invalid).is_err());
    assert!(keyseal_core::import_vault_file(&invalid, &target).is_err());
    assert!(!target.exists());

    let source = dir.path().join("source.keyseal");
    VaultSession::create(&source, MASTER).unwrap();
    assert!(keyseal_core::import_vault_file(&source, &source).is_err());
}

#[test]
fn duplicate_credential_ids_are_detected() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("vault.keyseal");
    let mut session = VaultSession::create(&path, MASTER).unwrap();
    let passkey = PasskeyData::generate("example.com", "", "alice", "", true, false).unwrap();
    let id_b64 = passkey.credential_id_b64.clone();
    let item = Item::new_passkey("Example", "", passkey);
    let item_id = item.id;
    session.vault_mut().upsert(item);
    assert!(session.vault().credential_id_exists(&id_b64, None));
    assert!(!session.vault().credential_id_exists(&id_b64, Some(item_id)));
}
