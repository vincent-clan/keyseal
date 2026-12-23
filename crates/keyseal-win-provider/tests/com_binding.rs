use std::ffi::c_void;
use std::path::PathBuf;

use keyseal_core::vault::VaultSession;
use keyseal_core::Item;
use keyseal_win_provider::PROVIDER_CLSID;
use tempfile::tempdir;
use windows::core::{Interface, GUID, PCSTR, PCWSTR, PWSTR};
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::Security::Credentials::{CredUnPackAuthenticationBufferW, CRED_PACK_FLAGS};
use windows::Win32::System::Com::{CoTaskMemFree, IClassFactory};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Shell::{ICredentialProvider, ICredentialProviderCredential, CPUS_CREDUI};

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn dll_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("debug")
        .join("keyseal_win_provider.dll")
}

fn free_pwstr(ptr: PWSTR) {
    if !ptr.is_null() {
        unsafe { CoTaskMemFree(Some(ptr.0 as *const c_void)) };
    }
}

#[test]
fn dll_provider_unlocks_and_serializes_credential() {
    let dir = tempdir().unwrap();
    std::env::set_var("KEYSEAL_DATA_DIR", dir.path());
    let vault_path = dir.path().join("vault.keyseal");
    let mut session = VaultSession::create(&vault_path, "master-pass").unwrap();
    session.vault_mut().upsert(Item::new_login(
        "GitHub",
        "alice@example.com",
        "gh-secret-123",
        "https://github.com/login",
        "",
    ));
    session.vault_mut().upsert(Item::new_login(
        "Example",
        "bob",
        "example-secret",
        "https://example.com",
        "",
    ));
    session.save().unwrap();
    drop(session);

    let dll = dll_path();
    assert!(
        dll.is_file(),
        "{} is missing; run `cargo build -p keyseal-win-provider` first",
        dll.display()
    );
    let dll_wide = wide(&dll.display().to_string());
    let module: HMODULE = unsafe { LoadLibraryW(PCWSTR::from_raw(dll_wide.as_ptr())) }
        .expect("LoadLibraryW keyseal_win_provider.dll");

    struct ModuleGuard(HMODULE);
    impl Drop for ModuleGuard {
        fn drop(&mut self) {
            let _ = unsafe { FreeLibrary(self.0) };
        }
    }
    let _guard = ModuleGuard(module);

    let proc_name = b"DllGetClassObject\0";
    let proc = unsafe { GetProcAddress(module, PCSTR::from_raw(proc_name.as_ptr())) }
        .expect("DllGetClassObject export");
    let get_class_object: unsafe extern "system" fn(
        *const GUID,
        *const GUID,
        *mut *mut c_void,
    ) -> windows::core::HRESULT = unsafe { std::mem::transmute(proc) };

    let mut factory_raw = std::ptr::null_mut();
    let hr = unsafe { get_class_object(&PROVIDER_CLSID, &IClassFactory::IID, &mut factory_raw) };
    assert!(hr.is_ok(), "DllGetClassObject failed: {hr:?}");
    let factory = unsafe { IClassFactory::from_raw(factory_raw) };

    let provider: ICredentialProvider =
        unsafe { factory.CreateInstance(None) }.expect("ICredentialProvider via IClassFactory");
    unsafe { provider.SetUsageScenario(CPUS_CREDUI, 0) }.unwrap();

    let mut field_count = 0u32;
    let mut default = 0u32;
    let mut autologon = windows::core::BOOL::default();
    unsafe { provider.GetCredentialCount(&mut field_count, &mut default, &mut autologon) }.unwrap();
    assert_eq!(field_count, 1);
    assert_eq!(default, 0);
    assert!(!autologon.as_bool());

    assert_eq!(unsafe { provider.GetFieldDescriptorCount() }.unwrap(), 9);
    for index in 0..9 {
        let descriptor = unsafe { provider.GetFieldDescriptorAt(index) }.unwrap();
        assert_eq!(unsafe { (*descriptor).dwFieldID }, index);
        unsafe {
            free_pwstr((*descriptor).pszLabel);
            CoTaskMemFree(Some(descriptor as *const c_void));
        }
    }

    let credential: ICredentialProviderCredential = unsafe { provider.GetCredentialAt(0) }.unwrap();

    let set_string = |field: u32, value: &str| {
        let w = wide(value);
        unsafe { credential.SetStringValue(field, PCWSTR::from_raw(w.as_ptr())) }.unwrap();
    };
    let get_string = |field: u32| -> String {
        let ptr = unsafe { credential.GetStringValue(field) }.unwrap();
        let value = unsafe { ptr.to_string() }.unwrap_or_default();
        free_pwstr(ptr);
        value
    };

    set_string(1, "github");
    set_string(2, "wrong-password");
    unsafe { credential.CommandLinkClicked(3) }.unwrap();
    let mut count = 0u32;
    let mut selected = 0u32;
    unsafe { credential.GetComboBoxValueCount(4, &mut count, &mut selected) }.unwrap();
    assert_eq!(count, 0);
    assert!(get_string(7).contains("主密码不正确"));

    set_string(2, "master-pass");
    unsafe { credential.CommandLinkClicked(3) }.unwrap();
    unsafe { credential.GetComboBoxValueCount(4, &mut count, &mut selected) }.unwrap();
    assert_eq!(count, 1);
    assert_eq!(selected, 0);
    let label_ptr = unsafe { credential.GetComboBoxValueAt(4, 0) }.unwrap();
    let label = unsafe { label_ptr.to_string() }.unwrap();
    free_pwstr(label_ptr);
    assert!(label.contains("GitHub"));
    assert_eq!(get_string(5), "alice@example.com");
    assert_eq!(get_string(6), "gh-secret-123");

    let mut response = windows::Win32::UI::Shell::CREDENTIAL_PROVIDER_GET_SERIALIZATION_RESPONSE(0);
    let mut serialization: windows::Win32::UI::Shell::CREDENTIAL_PROVIDER_CREDENTIAL_SERIALIZATION =
        unsafe { std::mem::zeroed() };
    let mut status_text = PWSTR::null();
    let mut status_icon = windows::Win32::UI::Shell::CPSI_NONE;
    unsafe {
        credential.GetSerialization(
            &mut response,
            &mut serialization,
            &mut status_text,
            &mut status_icon,
        )
    }
    .unwrap();
    assert_eq!(
        response,
        windows::Win32::UI::Shell::CPGSR_RETURN_CREDENTIAL_FINISHED
    );
    assert!(serialization.cbSerialization > 0);
    assert!(!serialization.rgbSerialization.is_null());
    assert_eq!(serialization.clsidCredentialProvider, PROVIDER_CLSID);

    let mut username = vec![0u16; 256];
    let mut domain = vec![0u16; 256];
    let mut password = vec![0u16; 256];
    let mut username_len = username.len() as u32;
    let mut domain_len = domain.len() as u32;
    let mut password_len = password.len() as u32;
    unsafe {
        CredUnPackAuthenticationBufferW(
            CRED_PACK_FLAGS(0),
            serialization.rgbSerialization as *const c_void,
            serialization.cbSerialization,
            Some(PWSTR::from_raw(username.as_mut_ptr())),
            &mut username_len,
            Some(PWSTR::from_raw(domain.as_mut_ptr())),
            Some(&mut domain_len as *mut u32),
            Some(PWSTR::from_raw(password.as_mut_ptr())),
            &mut password_len,
        )
    }
    .expect("CredUnPackAuthenticationBufferW");
    let username = String::from_utf16_lossy(
        &username[..username_len as usize]
            .iter()
            .copied()
            .take_while(|ch| *ch != 0)
            .collect::<Vec<_>>(),
    );
    let password = String::from_utf16_lossy(
        &password[..password_len as usize]
            .iter()
            .copied()
            .take_while(|ch| *ch != 0)
            .collect::<Vec<_>>(),
    );
    assert_eq!(username, "alice@example.com");
    assert_eq!(password, "gh-secret-123");

    unsafe {
        CoTaskMemFree(Some(serialization.rgbSerialization as *const c_void));
        if !status_text.is_null() {
            free_pwstr(status_text);
        }
    }
    drop(credential);
    drop(provider);
    drop(factory);
}
