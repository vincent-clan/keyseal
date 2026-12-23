#![cfg(windows)]
//! Windows Credential Provider for Keyseal.
//!
//! The provider is deliberately limited to the Credential UI (`CPUS_CREDUI`)
//! scenario. It does not register a logon/unlock tile, so a bug here cannot
//! affect the Windows sign-in screen. To use it, a caller has to invoke
//! `CredUIPromptForWindowsCredentials` (for example the `keyseal-cred-demo`
//! helper or an application that shows a Windows credential prompt).
//!
//! The DLL is registered machine-wide by `install-credential-provider.ps1`
//! (administrator required). The vault master password is entered in the
//! provider UI and is never written to disk by the provider.

use std::ffi::c_void;
use std::mem;
use std::path::PathBuf;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Arc, Mutex};

use keyseal_core::storage;
use keyseal_core::vault::VaultSession;
use keyseal_core::{CoreError, Item, ItemData};
use windows::core::{implement, Interface, Ref, GUID, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL,
    E_OUTOFMEMORY, E_POINTER, S_FALSE, S_OK,
};
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::Security::Authentication::Identity::{
    LsaConnectUntrusted, LsaDeregisterLogonProcess, LsaLookupAuthenticationPackage, LSA_STRING,
};
use windows::Win32::Security::Credentials::{CredPackAuthenticationBufferW, CRED_PACK_FLAGS};
use windows::Win32::System::Com::{CoTaskMemAlloc, IClassFactory, IClassFactory_Impl};
use windows::Win32::UI::Shell::{
    ICredentialProvider, ICredentialProviderCredential, ICredentialProviderCredentialEvents,
    ICredentialProviderCredential_Impl, ICredentialProviderEvents, ICredentialProvider_Impl,
    CPFG_CREDENTIAL_PROVIDER_LABEL, CPFIS_FOCUSED, CPFIS_NONE, CPFS_DISPLAY_IN_BOTH,
    CPFS_DISPLAY_IN_SELECTED_TILE, CPFT_COMBOBOX, CPFT_COMMAND_LINK, CPFT_EDIT_TEXT,
    CPFT_LARGE_TEXT, CPFT_PASSWORD_TEXT, CPFT_SMALL_TEXT, CPFT_SUBMIT_BUTTON,
    CPGSR_NO_CREDENTIAL_NOT_FINISHED, CPGSR_RETURN_CREDENTIAL_FINISHED, CPSI_ERROR, CPSI_NONE,
    CPUS_CHANGE_PASSWORD, CPUS_CREDUI, CPUS_LOGON, CPUS_UNLOCK_WORKSTATION,
    CREDENTIAL_PROVIDER_CREDENTIAL_SERIALIZATION, CREDENTIAL_PROVIDER_FIELD_DESCRIPTOR,
    CREDENTIAL_PROVIDER_FIELD_INTERACTIVE_STATE, CREDENTIAL_PROVIDER_FIELD_STATE,
    CREDENTIAL_PROVIDER_FIELD_TYPE, CREDENTIAL_PROVIDER_GET_SERIALIZATION_RESPONSE,
    CREDENTIAL_PROVIDER_NO_DEFAULT, CREDENTIAL_PROVIDER_STATUS_ICON,
    CREDENTIAL_PROVIDER_USAGE_SCENARIO,
};
use zeroize::Zeroizing;

/// `{7C4AE8F2-5C1B-4D9A-A2F6-3D8E1B5C6A70}` — keep in sync with the
/// PowerShell registration scripts.
pub const PROVIDER_CLSID: GUID = GUID::from_u128(0x7c4ae8f2_5c1b_4d9a_a2f6_3d8e1b5c6a70);

const FIELD_LABEL: u32 = 0;
const FIELD_SEARCH: u32 = 1;
const FIELD_MASTER: u32 = 2;
const FIELD_UNLOCK: u32 = 3;
const FIELD_COMBO: u32 = 4;
const FIELD_USERNAME: u32 = 5;
const FIELD_PASSWORD: u32 = 6;
const FIELD_STATUS: u32 = 7;
const FIELD_SUBMIT: u32 = 8;
const FIELD_COUNT: u32 = 9;

struct FieldSpec {
    id: u32,
    kind: CREDENTIAL_PROVIDER_FIELD_TYPE,
    label: &'static str,
    label_guid: GUID,
}

fn field_specs() -> [FieldSpec; FIELD_COUNT as usize] {
    [
        FieldSpec {
            id: FIELD_LABEL,
            kind: CPFT_LARGE_TEXT,
            label: "Keyseal",
            label_guid: CPFG_CREDENTIAL_PROVIDER_LABEL,
        },
        FieldSpec {
            id: FIELD_SEARCH,
            kind: CPFT_EDIT_TEXT,
            label: "筛选（网站 / 标题 / 用户名，可留空）",
            label_guid: GUID::zeroed(),
        },
        FieldSpec {
            id: FIELD_MASTER,
            kind: CPFT_PASSWORD_TEXT,
            label: "主密码",
            label_guid: GUID::zeroed(),
        },
        FieldSpec {
            id: FIELD_UNLOCK,
            kind: CPFT_COMMAND_LINK,
            label: "解锁并读取保险库",
            label_guid: GUID::zeroed(),
        },
        FieldSpec {
            id: FIELD_COMBO,
            kind: CPFT_COMBOBOX,
            label: "选择登录项",
            label_guid: GUID::zeroed(),
        },
        FieldSpec {
            id: FIELD_USERNAME,
            kind: CPFT_EDIT_TEXT,
            label: "用户名",
            label_guid: GUID::zeroed(),
        },
        FieldSpec {
            id: FIELD_PASSWORD,
            kind: CPFT_PASSWORD_TEXT,
            label: "密码",
            label_guid: GUID::zeroed(),
        },
        FieldSpec {
            id: FIELD_STATUS,
            kind: CPFT_SMALL_TEXT,
            label: "状态",
            label_guid: GUID::zeroed(),
        },
        FieldSpec {
            id: FIELD_SUBMIT,
            kind: CPFT_SUBMIT_BUTTON,
            label: "使用凭据",
            label_guid: GUID::zeroed(),
        },
    ]
}

fn alloc_wide(value: &str) -> windows::core::Result<PWSTR> {
    let wide: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    let byte_len = wide.len().checked_mul(2).ok_or(E_OUTOFMEMORY)?;
    let ptr = unsafe { CoTaskMemAlloc(byte_len) } as *mut u16;
    if ptr.is_null() {
        return Err(E_OUTOFMEMORY.into());
    }
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        Ok(PWSTR::from_raw(ptr))
    }
}

fn wide_vec(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn parse_wide(psz: &PCWSTR) -> String {
    if psz.is_null() {
        return String::new();
    }
    unsafe { psz.to_string().unwrap_or_default() }
}

fn resolve_vault_path() -> PathBuf {
    if let Some(path) = std::env::var_os("KEYSEAL_VAULT_PATH") {
        if !path.is_empty() {
            return PathBuf::from(path);
        }
    }
    storage::default_vault_path()
}

#[derive(Clone)]
struct Entry {
    label: String,
    username: String,
    password: Zeroizing<String>,
    search_text: String,
}

impl Entry {
    fn from_item(item: &Item) -> Option<Self> {
        let ItemData::Login(login) = &item.data else {
            return None;
        };
        if login.password.is_empty() {
            return None;
        }
        let title = if item.title.trim().is_empty() {
            login.username.clone()
        } else {
            item.title.clone()
        };
        let label = if login.username.is_empty() {
            title.clone()
        } else {
            format!("{title} — {}", login.username)
        };
        let search_text =
            format!("{} {} {} {}", title, login.username, login.url, item.notes).to_lowercase();
        Some(Self {
            label,
            username: login.username.clone(),
            password: Zeroizing::new(login.password.clone()),
            search_text,
        })
    }
}

struct TileState {
    self_ptr: AtomicPtr<c_void>,
    events: Option<ICredentialProviderCredentialEvents>,
    search: String,
    master_password: Zeroizing<String>,
    status: String,
    entries: Vec<Entry>,
    selected: usize,
    ui_combo_len: usize,
    username: String,
    password: Zeroizing<String>,
    unlocked: bool,
}

impl TileState {
    fn new() -> Self {
        Self {
            self_ptr: AtomicPtr::new(std::ptr::null_mut()),
            events: None,
            search: String::new(),
            master_password: Zeroizing::new(String::new()),
            status: String::new(),
            entries: Vec::new(),
            selected: 0,
            ui_combo_len: 0,
            username: String::new(),
            password: Zeroizing::new(String::new()),
            unlocked: false,
        }
    }

    fn clear_secrets(&mut self) {
        self.entries.clear();
        self.selected = 0;
        self.username.clear();
        self.password = Zeroizing::new(String::new());
        self.master_password = Zeroizing::new(String::new());
        self.status.clear();
        self.unlocked = false;
    }
}

/// A single credential tile shown in the Credential UI.
#[implement(ICredentialProviderCredential)]
pub struct CredentialTile {
    state: Arc<Mutex<TileState>>,
}

impl CredentialTile {
    fn new_interface() -> ICredentialProviderCredential {
        let tile = Self {
            state: Arc::new(Mutex::new(TileState::new())),
        };
        let shared = tile.state.clone();
        let interface: ICredentialProviderCredential = tile.into();
        shared
            .lock()
            .unwrap()
            .self_ptr
            .store(interface.as_raw() as *mut c_void, Ordering::SeqCst);
        interface
    }

    fn event_target(
        state: &TileState,
    ) -> Option<(
        ICredentialProviderCredentialEvents,
        ICredentialProviderCredential,
    )> {
        let events = state.events.clone()?;
        let raw = state.self_ptr.load(Ordering::SeqCst);
        if raw.is_null() {
            return None;
        }
        let ptr = raw as *mut c_void;
        let unknown = unsafe { windows::core::IUnknown::from_raw_borrowed(&ptr)?.clone() };
        let credential: ICredentialProviderCredential = unknown.cast().ok()?;
        Some((events, credential))
    }

    fn sync_all_to_ui(&self) {
        let snapshot = {
            let state = self.state.lock().unwrap();
            let target = Self::event_target(&state);
            let labels: Vec<String> = state
                .entries
                .iter()
                .map(|entry| entry.label.clone())
                .collect();
            (
                target,
                state.ui_combo_len,
                labels,
                state.selected,
                state.username.clone(),
                state.password.clone(),
                state.status.clone(),
            )
        };
        let Some((events, credential)) = snapshot.0 else {
            self.state.lock().unwrap().ui_combo_len = snapshot.2.len();
            return;
        };
        let old_len = snapshot.1;
        let labels = snapshot.2;
        let selected = snapshot.3;
        for _ in 0..old_len {
            let _ = unsafe { events.DeleteFieldComboBoxItem(&credential, FIELD_COMBO, 0) };
        }
        for label in &labels {
            let wide = wide_vec(label);
            let _ = unsafe {
                events.AppendFieldComboBoxItem(
                    &credential,
                    FIELD_COMBO,
                    PCWSTR::from_raw(wide.as_ptr()),
                )
            };
        }
        if !labels.is_empty() {
            let _ = unsafe {
                events.SetFieldComboBoxSelectedItem(&credential, FIELD_COMBO, selected as u32)
            };
        }
        let fields = [
            (FIELD_USERNAME, snapshot.4.as_str()),
            (FIELD_PASSWORD, snapshot.5.as_str()),
            (FIELD_STATUS, snapshot.6.as_str()),
        ];
        for (field, value) in fields {
            let wide = wide_vec(value);
            let _ = unsafe {
                events.SetFieldString(&credential, field, PCWSTR::from_raw(wide.as_ptr()))
            };
        }
        self.state.lock().unwrap().ui_combo_len = labels.len();
    }

    fn sync_selection_to_ui(&self) {
        let snapshot = {
            let state = self.state.lock().unwrap();
            (
                Self::event_target(&state),
                state.username.clone(),
                state.password.clone(),
                state.status.clone(),
            )
        };
        let Some((events, credential)) = snapshot.0 else {
            return;
        };
        let fields = [
            (FIELD_USERNAME, snapshot.1.as_str()),
            (FIELD_PASSWORD, snapshot.2.as_str()),
            (FIELD_STATUS, snapshot.3.as_str()),
        ];
        for (field, value) in fields {
            let wide = wide_vec(value);
            let _ = unsafe {
                events.SetFieldString(&credential, field, PCWSTR::from_raw(wide.as_ptr()))
            };
        }
    }

    fn unlock(&self) {
        let master = {
            let state = self.state.lock().unwrap();
            state.master_password.clone()
        };
        if master.trim().is_empty() {
            self.state.lock().unwrap().status = "请输入主密码".into();
            self.state.lock().unwrap().clear_secrets();
            self.sync_all_to_ui();
            return;
        }
        let vault_path = resolve_vault_path();
        let session = match VaultSession::open(&vault_path, &master) {
            Ok(session) => session,
            Err(CoreError::InvalidPassword | CoreError::InvalidPasswordOrCorrupt) => {
                let mut state = self.state.lock().unwrap();
                state.clear_secrets();
                state.status = "主密码不正确，或保险库文件已损坏".into();
                drop(state);
                self.sync_all_to_ui();
                return;
            }
            Err(CoreError::VaultNotFound(_)) => {
                let mut state = self.state.lock().unwrap();
                state.clear_secrets();
                state.status = "找不到 Keyseal 保险库，请先打开 Keyseal 桌面端创建保险库".into();
                drop(state);
                self.sync_all_to_ui();
                return;
            }
            Err(err) => {
                let mut state = self.state.lock().unwrap();
                state.clear_secrets();
                state.status = format!("读取保险库失败：{err}");
                drop(state);
                self.sync_all_to_ui();
                return;
            }
        };

        let mut entries: Vec<Entry> = session
            .vault()
            .items
            .iter()
            .filter_map(Entry::from_item)
            .filter(|entry| {
                let query = {
                    let state = self.state.lock().unwrap();
                    state.search.trim().to_lowercase()
                };
                query.is_empty() || entry.search_text.contains(&query)
            })
            .collect();
        entries.sort_by(|a, b| {
            a.label
                .to_lowercase()
                .cmp(&b.label.to_lowercase())
                .then_with(|| a.username.cmp(&b.username))
        });

        let count = entries.len();
        let status = if count == 0 {
            "没有匹配的登录项".to_string()
        } else {
            format!("已读取 {count} 个匹配项，选择后点击“使用凭据”")
        };
        let first = entries.first().cloned();
        {
            let mut state = self.state.lock().unwrap();
            state.entries = entries;
            state.selected = 0;
            state.status = status;
            state.unlocked = true;
            if let Some(entry) = first {
                state.username = entry.username;
                state.password = entry.password;
            } else {
                state.username.clear();
                state.password = Zeroizing::new(String::new());
            }
        }
        self.sync_all_to_ui();
    }
}

impl ICredentialProviderCredential_Impl for CredentialTile_Impl {
    fn Advise(&self, pcpce: Ref<ICredentialProviderCredentialEvents>) -> windows::core::Result<()> {
        self.state.lock().unwrap().events = pcpce.cloned();
        Ok(())
    }

    fn UnAdvise(&self) -> windows::core::Result<()> {
        self.state.lock().unwrap().events = None;
        Ok(())
    }

    fn SetSelected(&self) -> windows::core::Result<windows::core::BOOL> {
        Ok(false.into())
    }

    fn SetDeselected(&self) -> windows::core::Result<()> {
        let mut state = self.state.lock().unwrap();
        state.clear_secrets();
        Ok(())
    }

    fn GetFieldState(
        &self,
        dwfieldid: u32,
        pcpfs: *mut CREDENTIAL_PROVIDER_FIELD_STATE,
        pcpfis: *mut CREDENTIAL_PROVIDER_FIELD_INTERACTIVE_STATE,
    ) -> windows::core::Result<()> {
        if pcpfs.is_null() || pcpfis.is_null() {
            return Err(E_POINTER.into());
        }
        let (field_state, interactive_state) = match dwfieldid {
            FIELD_LABEL => (CPFS_DISPLAY_IN_BOTH, CPFIS_NONE),
            FIELD_SEARCH | FIELD_UNLOCK | FIELD_COMBO | FIELD_USERNAME | FIELD_PASSWORD
            | FIELD_STATUS | FIELD_SUBMIT => (CPFS_DISPLAY_IN_SELECTED_TILE, CPFIS_NONE),
            FIELD_MASTER => (CPFS_DISPLAY_IN_SELECTED_TILE, CPFIS_FOCUSED),
            _ => return Err(E_INVALIDARG.into()),
        };
        unsafe {
            *pcpfs = field_state;
            *pcpfis = interactive_state;
        }
        Ok(())
    }

    fn GetStringValue(&self, dwfieldid: u32) -> windows::core::Result<PWSTR> {
        let state = self.state.lock().unwrap();
        let value = match dwfieldid {
            FIELD_LABEL => "Keyseal".to_string(),
            FIELD_SEARCH => state.search.clone(),
            FIELD_MASTER => state.master_password.to_string(),
            FIELD_UNLOCK => "解锁并读取保险库".to_string(),
            FIELD_USERNAME => state.username.clone(),
            FIELD_PASSWORD => state.password.to_string(),
            FIELD_STATUS => state.status.clone(),
            FIELD_COMBO | FIELD_SUBMIT => String::new(),
            _ => return Err(E_INVALIDARG.into()),
        };
        drop(state);
        alloc_wide(&value)
    }

    fn GetBitmapValue(&self, _dwfieldid: u32) -> windows::core::Result<HBITMAP> {
        Ok(HBITMAP::default())
    }

    fn GetCheckboxValue(
        &self,
        _dwfieldid: u32,
        _pbchecked: *mut windows::core::BOOL,
        _ppszlabel: *mut PWSTR,
    ) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn GetSubmitButtonValue(&self, dwfieldid: u32) -> windows::core::Result<u32> {
        if dwfieldid == FIELD_SUBMIT {
            Ok(FIELD_PASSWORD)
        } else {
            Err(E_INVALIDARG.into())
        }
    }

    fn GetComboBoxValueCount(
        &self,
        dwfieldid: u32,
        pcitems: *mut u32,
        pdwselecteditem: *mut u32,
    ) -> windows::core::Result<()> {
        if dwfieldid != FIELD_COMBO {
            return Err(E_INVALIDARG.into());
        }
        if pcitems.is_null() || pdwselecteditem.is_null() {
            return Err(E_POINTER.into());
        }
        let state = self.state.lock().unwrap();
        unsafe {
            *pcitems = state.entries.len() as u32;
            *pdwselecteditem = if state.entries.is_empty() {
                0
            } else {
                state.selected.min(state.entries.len() - 1) as u32
            };
        }
        Ok(())
    }

    fn GetComboBoxValueAt(&self, dwfieldid: u32, dwitem: u32) -> windows::core::Result<PWSTR> {
        if dwfieldid != FIELD_COMBO {
            return Err(E_INVALIDARG.into());
        }
        let label = {
            let state = self.state.lock().unwrap();
            state
                .entries
                .get(dwitem as usize)
                .map(|entry| entry.label.clone())
                .ok_or(E_INVALIDARG)?
        };
        alloc_wide(&label)
    }

    fn SetStringValue(&self, dwfieldid: u32, psz: &PCWSTR) -> windows::core::Result<()> {
        let value = parse_wide(psz);
        let mut state = self.state.lock().unwrap();
        match dwfieldid {
            FIELD_SEARCH => state.search = value,
            FIELD_MASTER => {
                state.master_password = Zeroizing::new(value);
                // A changed master password invalidates previously unlocked
                // entries; the user clicks the command link again to refresh.
                state.entries.clear();
                state.selected = 0;
                state.username.clear();
                state.password = Zeroizing::new(String::new());
                state.status.clear();
                state.unlocked = false;
            }
            FIELD_USERNAME => state.username = value,
            FIELD_PASSWORD => state.password = Zeroizing::new(value),
            _ => return Err(E_INVALIDARG.into()),
        }
        Ok(())
    }

    fn SetCheckboxValue(
        &self,
        _dwfieldid: u32,
        _bchecked: windows::core::BOOL,
    ) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn SetComboBoxSelectedValue(
        &self,
        dwfieldid: u32,
        dwselecteditem: u32,
    ) -> windows::core::Result<()> {
        if dwfieldid != FIELD_COMBO {
            return Err(E_INVALIDARG.into());
        }
        let mut state = self.state.lock().unwrap();
        let Some(entry) = state.entries.get(dwselecteditem as usize).cloned() else {
            return Err(E_INVALIDARG.into());
        };
        state.selected = dwselecteditem as usize;
        state.username = entry.username;
        state.password = entry.password;
        state.status = format!("已选择：{}", entry.label);
        drop(state);
        self.sync_selection_to_ui();
        Ok(())
    }

    fn CommandLinkClicked(&self, dwfieldid: u32) -> windows::core::Result<()> {
        if dwfieldid != FIELD_UNLOCK {
            return Err(E_INVALIDARG.into());
        }
        self.unlock();
        Ok(())
    }

    fn GetSerialization(
        &self,
        pcpgsr: *mut CREDENTIAL_PROVIDER_GET_SERIALIZATION_RESPONSE,
        pcpcs: *mut CREDENTIAL_PROVIDER_CREDENTIAL_SERIALIZATION,
        ppszoptionalstatustext: *mut PWSTR,
        pcpsioptionalstatusicon: *mut CREDENTIAL_PROVIDER_STATUS_ICON,
    ) -> windows::core::Result<()> {
        if pcpgsr.is_null() || pcpcs.is_null() || ppszoptionalstatustext.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe {
            *pcpgsr = CPGSR_NO_CREDENTIAL_NOT_FINISHED;
            *ppszoptionalstatustext = PWSTR::null();
            if !pcpsioptionalstatusicon.is_null() {
                *pcpsioptionalstatusicon = CPSI_NONE;
            }
        }
        let (username, password, unlocked) = {
            let state = self.state.lock().unwrap();
            (
                state.username.clone(),
                state.password.clone(),
                state.unlocked,
            )
        };
        if !unlocked || password.is_empty() || username.trim().is_empty() {
            let message = if !unlocked {
                "请先输入主密码并点击“解锁并读取保险库”"
            } else {
                "请选择登录项并填写用户名和密码"
            };
            unsafe {
                *ppszoptionalstatustext = alloc_wide(message)?;
                if !pcpsioptionalstatusicon.is_null() {
                    *pcpsioptionalstatusicon = CPSI_ERROR;
                }
            }
            return Ok(());
        }

        let user_wide = wide_vec(username.trim());
        let pass_wide = wide_vec(password.as_str());
        let mut size = 0u32;
        let _ = unsafe {
            CredPackAuthenticationBufferW(
                CRED_PACK_FLAGS(0),
                PCWSTR::from_raw(user_wide.as_ptr()),
                PCWSTR::from_raw(pass_wide.as_ptr()),
                None,
                &mut size,
            )
        };
        if size == 0 {
            unsafe {
                *ppszoptionalstatustext = alloc_wide("无法打包凭据（用户名或密码格式无效）")?;
                if !pcpsioptionalstatusicon.is_null() {
                    *pcpsioptionalstatusicon = CPSI_ERROR;
                }
            }
            return Ok(());
        }
        let buffer = unsafe { CoTaskMemAlloc(size as usize) } as *mut u8;
        if buffer.is_null() {
            return Err(E_OUTOFMEMORY.into());
        }
        if let Err(err) = unsafe {
            CredPackAuthenticationBufferW(
                CRED_PACK_FLAGS(0),
                PCWSTR::from_raw(user_wide.as_ptr()),
                PCWSTR::from_raw(pass_wide.as_ptr()),
                Some(buffer),
                &mut size,
            )
        } {
            unsafe {
                windows::Win32::System::Com::CoTaskMemFree(Some(buffer as *const c_void));
                *ppszoptionalstatustext = alloc_wide(&format!("打包凭据失败：{err}"))?;
                if !pcpsioptionalstatusicon.is_null() {
                    *pcpsioptionalstatusicon = CPSI_ERROR;
                }
            }
            return Ok(());
        }
        let auth_package = retrieve_negotiate_auth_package().unwrap_or(0);
        unsafe {
            (*pcpcs).ulAuthenticationPackage = auth_package;
            (*pcpcs).clsidCredentialProvider = PROVIDER_CLSID;
            (*pcpcs).cbSerialization = size;
            (*pcpcs).rgbSerialization = buffer;
            *pcpgsr = CPGSR_RETURN_CREDENTIAL_FINISHED;
        }
        Ok(())
    }

    fn ReportResult(
        &self,
        _ntsstatus: windows::Win32::Foundation::NTSTATUS,
        _ntssubstatus: windows::Win32::Foundation::NTSTATUS,
        ppszoptionalstatustext: *mut PWSTR,
        _pcpsioptionalstatusicon: *mut CREDENTIAL_PROVIDER_STATUS_ICON,
    ) -> windows::core::Result<()> {
        if !ppszoptionalstatustext.is_null() {
            unsafe {
                *ppszoptionalstatustext = PWSTR::null();
            }
        }
        Ok(())
    }
}

struct ProviderState {
    scenario: Option<CREDENTIAL_PROVIDER_USAGE_SCENARIO>,
    events: Option<ICredentialProviderEvents>,
    advise_context: usize,
    credential: Option<ICredentialProviderCredential>,
}

#[implement(ICredentialProvider)]
pub struct CredentialProvider {
    state: Mutex<ProviderState>,
}

impl CredentialProvider {
    fn new() -> Self {
        Self {
            state: Mutex::new(ProviderState {
                scenario: None,
                events: None,
                advise_context: 0,
                credential: None,
            }),
        }
    }
}

impl ICredentialProvider_Impl for CredentialProvider_Impl {
    fn SetUsageScenario(
        &self,
        cpus: CREDENTIAL_PROVIDER_USAGE_SCENARIO,
        _dwflags: u32,
    ) -> windows::core::Result<()> {
        match cpus {
            CPUS_CREDUI | CPUS_LOGON | CPUS_UNLOCK_WORKSTATION | CPUS_CHANGE_PASSWORD => {
                self.state.lock().unwrap().scenario = Some(cpus);
                Ok(())
            }
            _ => Err(E_INVALIDARG.into()),
        }
    }

    fn SetSerialization(
        &self,
        _pcpcs: *const CREDENTIAL_PROVIDER_CREDENTIAL_SERIALIZATION,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn Advise(
        &self,
        pcpe: Ref<ICredentialProviderEvents>,
        upadvisecontext: usize,
    ) -> windows::core::Result<()> {
        let mut state = self.state.lock().unwrap();
        state.events = pcpe.cloned();
        state.advise_context = upadvisecontext;
        Ok(())
    }

    fn UnAdvise(&self) -> windows::core::Result<()> {
        let mut state = self.state.lock().unwrap();
        state.events = None;
        state.advise_context = 0;
        Ok(())
    }

    fn GetFieldDescriptorCount(&self) -> windows::core::Result<u32> {
        Ok(FIELD_COUNT)
    }

    fn GetFieldDescriptorAt(
        &self,
        dwindex: u32,
    ) -> windows::core::Result<*mut CREDENTIAL_PROVIDER_FIELD_DESCRIPTOR> {
        let spec = field_specs()
            .into_iter()
            .find(|spec| spec.id == dwindex)
            .ok_or(E_INVALIDARG)?;
        let descriptor = unsafe {
            CoTaskMemAlloc(mem::size_of::<CREDENTIAL_PROVIDER_FIELD_DESCRIPTOR>())
                as *mut CREDENTIAL_PROVIDER_FIELD_DESCRIPTOR
        };
        if descriptor.is_null() {
            return Err(E_OUTOFMEMORY.into());
        }
        let label = match alloc_wide(spec.label) {
            Ok(label) => label,
            Err(err) => {
                unsafe {
                    windows::Win32::System::Com::CoTaskMemFree(Some(descriptor as *const c_void));
                }
                return Err(err);
            }
        };
        unsafe {
            *descriptor = CREDENTIAL_PROVIDER_FIELD_DESCRIPTOR {
                dwFieldID: spec.id,
                cpft: spec.kind,
                pszLabel: label,
                guidFieldType: spec.label_guid,
            };
        }
        Ok(descriptor)
    }

    fn GetCredentialCount(
        &self,
        pdwcount: *mut u32,
        pdwdefault: *mut u32,
        pbautologonwithdefault: *mut windows::core::BOOL,
    ) -> windows::core::Result<()> {
        if pdwcount.is_null() || pdwdefault.is_null() || pbautologonwithdefault.is_null() {
            return Err(E_POINTER.into());
        }
        let state = self.state.lock().unwrap();
        let count = if state.scenario == Some(CPUS_CREDUI) {
            1
        } else {
            0
        };
        unsafe {
            *pdwcount = count;
            *pdwdefault = if count == 0 {
                CREDENTIAL_PROVIDER_NO_DEFAULT
            } else {
                0
            };
            *pbautologonwithdefault = false.into();
        }
        Ok(())
    }

    fn GetCredentialAt(
        &self,
        dwindex: u32,
    ) -> windows::core::Result<ICredentialProviderCredential> {
        let mut state = self.state.lock().unwrap();
        if state.scenario != Some(CPUS_CREDUI) || dwindex != 0 {
            return Err(E_INVALIDARG.into());
        }
        if let Some(credential) = &state.credential {
            return Ok(credential.clone());
        }
        let credential = CredentialTile::new_interface();
        state.credential = Some(credential.clone());
        Ok(credential)
    }
}

#[implement(IClassFactory)]
pub struct ProviderFactory;

impl IClassFactory_Impl for ProviderFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Ref<windows::core::IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        if ppvobject.is_null() || riid.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe {
            *ppvobject = std::ptr::null_mut();
        }
        if !punkouter.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let provider: ICredentialProvider = CredentialProvider::new().into();
        let hr = unsafe { provider.query(riid, ppvobject) };
        hr.ok()
    }

    fn LockServer(&self, _flock: windows::core::BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

fn retrieve_negotiate_auth_package() -> Option<u32> {
    let mut lsa_handle = windows::Win32::Foundation::HANDLE::default();
    let connect = unsafe { LsaConnectUntrusted(&mut lsa_handle) };
    if connect != windows::Win32::Foundation::STATUS_SUCCESS {
        return None;
    }
    let package_name = b"Negotiate\0";
    let lsa_string = LSA_STRING {
        Length: (package_name.len() - 1) as u16,
        MaximumLength: package_name.len() as u16,
        Buffer: windows::core::PSTR(package_name.as_ptr() as *mut u8),
    };
    let mut package_id = 0u32;
    let lookup = unsafe {
        LsaLookupAuthenticationPackage(lsa_handle, &lsa_string, &mut package_id as *mut u32)
    };
    let _ = unsafe { LsaDeregisterLogonProcess(lsa_handle) };
    if lookup == windows::Win32::Foundation::STATUS_SUCCESS {
        Some(package_id)
    } else {
        None
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() {
        return E_POINTER;
    }
    unsafe {
        *ppv = std::ptr::null_mut();
    }
    if rclsid.is_null() || riid.is_null() {
        return E_INVALIDARG;
    }
    let rclsid = unsafe { *rclsid };
    let riid = unsafe { *riid };
    if rclsid != PROVIDER_CLSID {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = ProviderFactory.into();
    let hr = unsafe { factory.query(&riid, ppv) };
    if hr.is_ok() {
        S_OK
    } else {
        E_NOINTERFACE
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllCanUnloadNow() -> HRESULT {
    // Keep the DLL loaded for the lifetime of the calling process. Credential
    // UI hosts are short-lived; avoiding unload races is more valuable here.
    S_FALSE
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::PCWSTR;

    fn wide(value: &str) -> Vec<u16> {
        wide_vec(value)
    }

    #[test]
    fn field_specs_are_unique_and_cover_all_ids() {
        let specs = field_specs();
        assert_eq!(specs.len(), FIELD_COUNT as usize);
        for (index, spec) in specs.iter().enumerate() {
            assert_eq!(spec.id, index as u32);
        }
    }

    #[test]
    fn entry_ignores_non_logins_and_empty_passwords() {
        let login = Item::new_login("GitHub", "alice", "secret", "https://github.com", "");
        assert!(Entry::from_item(&login).is_some());
        let empty = Item::new_login("Empty", "alice", "", "https://example.com", "");
        assert!(Entry::from_item(&empty).is_none());
        let note = Item::new_note("Note", "text");
        assert!(Entry::from_item(&note).is_none());
    }

    #[test]
    fn tile_rejects_invalid_field_ids() {
        let tile = CredentialTile::new_interface();
        let mut state = CREDENTIAL_PROVIDER_FIELD_STATE(99);
        let mut interactive = CREDENTIAL_PROVIDER_FIELD_INTERACTIVE_STATE(99);
        assert!(unsafe { tile.GetFieldState(99, &mut state, &mut interactive) }.is_err());
        let mut user = wide("alice");
        assert_eq!(
            unsafe { tile.SetStringValue(FIELD_USERNAME, PCWSTR::from_raw(user.as_mut_ptr())) }
                .is_ok(),
            true
        );
        assert!(unsafe { tile.SetStringValue(99, PCWSTR::from_raw(user.as_mut_ptr())) }.is_err());
    }
}
