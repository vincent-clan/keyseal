//! Registers the `.keyseal` vault file type with the host platform so vault
//! files show the Keyseal icon (and open in Keyseal where supported).
//!
//! All operations are per-user and best-effort: failures are logged and never
//! prevent the app from starting.

use std::path::Path;

/// Multi-resolution Windows `.ico` (16, 24, 32, 48, 64, 128, 256).
#[allow(dead_code)]
pub(crate) const ICON_ICO: &[u8] = include_bytes!("../../../assets/icons/keyseal.ico");
/// 256×256 PNG used for the macOS Finder custom icon.
#[allow(dead_code)]
pub(crate) const ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/keyseal-256.png");
#[allow(dead_code)]
pub(crate) const ICON_SVG: &str = include_str!("../../../assets/icons/logo.svg");
#[allow(dead_code)]
pub(crate) const ICON_PNGS: [&[u8]; 6] = [
    include_bytes!("../../../assets/icons/keyseal-16.png"),
    include_bytes!("../../../assets/icons/keyseal-32.png"),
    include_bytes!("../../../assets/icons/keyseal-48.png"),
    include_bytes!("../../../assets/icons/keyseal-64.png"),
    include_bytes!("../../../assets/icons/keyseal-128.png"),
    include_bytes!("../../../assets/icons/keyseal-256.png"),
];
#[allow(dead_code)]
pub(crate) const ICON_PNG_SIZES: [u32; 6] = [16, 32, 48, 64, 128, 256];

/// Registers the vault file type with the current user's desktop environment.
pub fn register() {
    imp::register();
}

/// Applies a per-file icon where the platform has no system-wide association
/// (currently macOS, using `NSWorkspace.setIcon:forFile:options:`).
pub fn decorate_vault(path: &Path) {
    imp::decorate_vault(path);
}

/// Removes the file association / icon registered by [`register`].
/// `vault_path` is used on macOS to clear the file's custom Finder icon.
pub fn unregister(vault_path: &Path) {
    imp::unregister(vault_path);
}

#[cfg(target_os = "windows")]
mod imp {
    use std::env;
    use std::ffi::OsStr;
    use std::fs;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyW, RegDeleteTreeW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ,
    };
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    use super::ICON_ICO;

    const CLASSES: &str = "Software\\Classes\\";
    const PROG_ID: &str = "Keyseal.Vault";

    fn wide(value: &OsStr) -> Vec<u16> {
        value.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn get_value(subkey: &str, name: &str) -> Option<String> {
        unsafe {
            let mut hkey: HKEY = std::ptr::null_mut();
            let rc = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                wide(OsStr::new(subkey)).as_ptr(),
                0,
                KEY_READ,
                &mut hkey,
            );
            if rc != ERROR_SUCCESS {
                return None;
            }
            let name_w = wide(OsStr::new(name));
            let mut kind = 0u32;
            let mut size = 0u32;
            let mut rc = RegQueryValueExW(
                hkey,
                name_w.as_ptr(),
                std::ptr::null(),
                &mut kind,
                std::ptr::null_mut(),
                &mut size,
            );
            if rc != ERROR_SUCCESS || kind != REG_SZ || size == 0 {
                RegCloseKey(hkey);
                return None;
            }
            let mut buf = vec![0u16; size as usize / 2 + 1];
            let mut cb = size;
            rc = RegQueryValueExW(
                hkey,
                name_w.as_ptr(),
                std::ptr::null(),
                &mut kind,
                buf.as_mut_ptr() as *mut u8,
                &mut cb,
            );
            RegCloseKey(hkey);
            if rc != ERROR_SUCCESS {
                return None;
            }
            let len = (cb as usize / 2).min(buf.len());
            let text = String::from_utf16_lossy(&buf[..len]);
            Some(text.trim_end_matches('\0').to_string())
        }
    }

    fn set_value(subkey: &str, name: &str, value: &str) -> Result<(), String> {
        unsafe {
            let mut hkey: HKEY = std::ptr::null_mut();
            let rc = RegCreateKeyW(
                HKEY_CURRENT_USER,
                wide(OsStr::new(subkey)).as_ptr(),
                &mut hkey,
            );
            if rc != ERROR_SUCCESS {
                return Err(format!("RegCreateKeyW({subkey}) failed: {rc}"));
            }
            let name_w = wide(OsStr::new(name));
            let value_w = wide(OsStr::new(value));
            let rc = RegSetValueExW(
                hkey,
                name_w.as_ptr(),
                0,
                REG_SZ,
                value_w.as_ptr() as *const u8,
                (value_w.len() * 2) as u32,
            );
            RegCloseKey(hkey);
            if rc != ERROR_SUCCESS {
                return Err(format!("RegSetValueExW({subkey}\\{name}) failed: {rc}"));
            }
            Ok(())
        }
    }

    fn icon_path() -> PathBuf {
        env::var_os("LOCALAPPDATA")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(keyseal_core::storage::app_data_dir)
            .join("Keyseal")
            .join("keyseal.ico")
    }

    /// Stores the `.ico` outside the vault folder and returns its path.
    fn install_icon() -> std::io::Result<PathBuf> {
        let path = icon_path();
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        if fs::read(&path).map_or(true, |existing| existing != ICON_ICO) {
            fs::write(&path, ICON_ICO)?;
        }
        Ok(path)
    }

    fn notify_shell() {
        unsafe {
            SHChangeNotify(
                SHCNE_ASSOCCHANGED as i32,
                SHCNF_IDLIST,
                std::ptr::null(),
                std::ptr::null(),
            );
        }
    }

    pub fn register() {
        let Ok(exe) = env::current_exe() else {
            return;
        };
        let icon = match install_icon() {
            Ok(path) => path,
            Err(err) => {
                log::warn!("failed to install .keyseal icon: {err}");
                return;
            }
        };
        let icon_value = format!("\"{}\",0", icon.display());
        let open_value = format!("\"{}\" \"%1\"", exe.display());
        let ext_key = format!("{CLASSES}.keyseal");
        let prog_key = format!("{CLASSES}{PROG_ID}");
        let default_icon_key = format!("{prog_key}\\DefaultIcon");
        let open_key = format!("{prog_key}\\shell\\open\\command");
        let entries: [(&str, &str, String); 5] = [
            (ext_key.as_str(), "", PROG_ID.to_string()),
            (
                ext_key.as_str(),
                "Content Type",
                "application/x-keyseal-vault".to_string(),
            ),
            (prog_key.as_str(), "", "Keyseal 保险库".to_string()),
            (default_icon_key.as_str(), "", icon_value),
            (open_key.as_str(), "", open_value),
        ];

        let mut changed = false;
        for (subkey, name, value) in entries {
            if get_value(subkey, name).as_deref() == Some(value.as_str()) {
                continue;
            }
            match set_value(subkey, name, &value) {
                Ok(()) => changed = true,
                Err(err) => log::warn!("{err}"),
            }
        }
        if changed {
            notify_shell();
        }
    }

    fn delete_tree(subkey: &str) -> bool {
        unsafe {
            RegDeleteTreeW(HKEY_CURRENT_USER, wide(OsStr::new(subkey)).as_ptr()) == ERROR_SUCCESS
        }
    }

    pub fn unregister(_vault_path: &Path) {
        let mut changed = false;
        for key in [format!("{CLASSES}.keyseal"), format!("{CLASSES}{PROG_ID}")] {
            changed |= delete_tree(&key);
        }
        if fs::remove_file(icon_path()).is_ok() {
            changed = true;
        }
        if changed {
            notify_shell();
        }
    }

    pub fn decorate_vault(_path: &Path) {}
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{c_void, CString};
    use std::path::Path;

    use super::ICON_PNG;

    type Id = *mut c_void;
    type Sel = *mut c_void;

    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const i8) -> Id;
        fn sel_registerName(name: *const i8) -> Sel;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
    }

    #[link(name = "AppKit", kind = "framework")]
    extern "C" {}
    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    unsafe fn class(name: &str) -> Id {
        let c = CString::new(name).unwrap();
        objc_getClass(c.as_ptr())
    }

    unsafe fn selector(name: &str) -> Sel {
        let c = CString::new(name).unwrap();
        sel_registerName(c.as_ptr())
    }

    unsafe fn send0<R>(obj: Id, sel: Sel) -> R {
        let f: extern "C" fn(Id, Sel) -> R =
            std::mem::transmute(objc_msgSend as *const () as usize);
        f(obj, sel)
    }

    unsafe fn send1<R, A>(obj: Id, sel: Sel, a: A) -> R {
        let f: extern "C" fn(Id, Sel, A) -> R =
            std::mem::transmute(objc_msgSend as *const () as usize);
        f(obj, sel, a)
    }

    unsafe fn send2<R, A, B>(obj: Id, sel: Sel, a: A, b: B) -> R {
        let f: extern "C" fn(Id, Sel, A, B) -> R =
            std::mem::transmute(objc_msgSend as *const () as usize);
        f(obj, sel, a, b)
    }

    unsafe fn send3<R, A, B, C>(obj: Id, sel: Sel, a: A, b: B, c: C) -> R {
        let f: extern "C" fn(Id, Sel, A, B, C) -> R =
            std::mem::transmute(objc_msgSend as *const () as usize);
        f(obj, sel, a, b, c)
    }

    /// Without an `.app` bundle macOS has no document type declaration, so a
    /// bare `.keyseal` file would stay generic. Attaching the app icon as the
    /// file's custom Finder icon gives the vault file the Keyseal icon.
    unsafe fn apply_file_icon(path: &Path, build_image: bool) -> bool {
        if !path.is_file() {
            return false;
        }
        let Some(path_str) = path.to_str() else {
            return false;
        };
        let Ok(c_path) = CString::new(path_str) else {
            return false;
        };
        let pool = objc_autoreleasePoolPush();
        let workspace = send0::<Id>(class("NSWorkspace"), selector("sharedWorkspace"));
        let mut was_set = false;
        if !workspace.is_null() {
            let image = if build_image {
                let bytes = ICON_PNG.as_ptr() as *const c_void;
                let data = send2::<Id, *const c_void, usize>(
                    class("NSData"),
                    selector("dataWithBytes:length:"),
                    bytes,
                    ICON_PNG.len(),
                );
                if data.is_null() {
                    std::ptr::null_mut()
                } else {
                    let alloc = send0::<Id>(class("NSImage"), selector("alloc"));
                    send1::<Id, Id>(alloc, selector("initWithData:"), data)
                }
            } else {
                // Passing nil resets the file to its default icon.
                std::ptr::null_mut()
            };
            if !build_image || !image.is_null() {
                let file = send1::<Id, *const i8>(
                    class("NSString"),
                    selector("stringWithUTF8String:"),
                    c_path.as_ptr(),
                );
                let ok = send3::<i8, Id, Id, usize>(
                    workspace,
                    selector("setIcon:forFile:options:"),
                    image,
                    file,
                    0,
                );
                if ok == 0 {
                    log::debug!(
                        "NSWorkspace could not update vault icon for {}",
                        path.display()
                    );
                } else {
                    was_set = true;
                }
            }
        }
        objc_autoreleasePoolPop(pool);
        was_set
    }

    pub fn decorate_vault(path: &Path) {
        unsafe {
            apply_file_icon(path, true);
        }
    }

    pub fn unregister(vault_path: &Path) {
        unsafe {
            apply_file_icon(vault_path, false);
        }
    }

    pub fn register() {}
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{ICON_PNGS, ICON_PNG_SIZES, ICON_SVG};

    const MIME_TYPE: &str = "application/x-keyseal-vault";

    const MIME_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-keyseal-vault">
    <comment>Keyseal vault</comment>
    <comment xml:lang="zh_CN">Keyseal 保险库</comment>
    <glob pattern="*.keyseal"/>
    <sub-class-of type="application/octet-stream"/>
    <generic-icon name="application-x-keyseal-vault"/>
  </mime-type>
</mime-info>
"#;

    fn data_home() -> Option<PathBuf> {
        if let Some(custom) = env::var_os("XDG_DATA_HOME") {
            if !custom.is_empty() {
                return Some(PathBuf::from(custom));
            }
        }
        env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
    }

    fn write_if_changed(path: &Path, bytes: &[u8]) -> bool {
        if fs::read(path).map_or(false, |current| current == bytes) {
            return false;
        }
        if let Some(parent) = path.parent() {
            if let Err(err) = fs::create_dir_all(parent) {
                log::warn!("failed to create {}: {err}", parent.display());
                return false;
            }
        }
        match fs::write(path, bytes) {
            Ok(()) => true,
            Err(err) => {
                log::warn!("failed to write {}: {err}", path.display());
                false
            }
        }
    }

    fn desktop_entry() -> Option<String> {
        let exe = env::current_exe().ok()?;
        let exe = exe
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('$', "\\$")
            .replace('`', "\\`");
        Some(format!(
            "[Desktop Entry]\nType=Application\nName=Keyseal\nComment=Local encrypted password vault\nExec=\"{exe}\" %f\nIcon=keyseal\nTerminal=false\nCategories=Utility;Security;\nMimeType={MIME_TYPE};\nStartupWMClass=Keyseal\n"
        ))
    }

    pub fn register() {
        let Some(data) = data_home() else {
            return;
        };
        let mut changed = false;
        changed |= write_if_changed(
            &data.join("mime").join("packages").join("keyseal.xml"),
            MIME_XML.as_bytes(),
        );
        changed |= write_if_changed(
            &data
                .join("icons")
                .join("hicolor")
                .join("scalable")
                .join("mimetypes")
                .join(format!("{MIME_TYPE}.svg")),
            ICON_SVG.as_bytes(),
        );
        for (index, size) in ICON_PNG_SIZES.iter().enumerate() {
            let dir = format!("{size}x{size}");
            let png = ICON_PNGS[index];
            changed |= write_if_changed(
                &data
                    .join("icons")
                    .join("hicolor")
                    .join(&dir)
                    .join("mimetypes")
                    .join(format!("{MIME_TYPE}.png")),
                png,
            );
            changed |= write_if_changed(
                &data
                    .join("icons")
                    .join("hicolor")
                    .join(&dir)
                    .join("apps")
                    .join("keyseal.png"),
                png,
            );
        }
        if let Some(entry) = desktop_entry() {
            changed |= write_if_changed(
                &data.join("applications").join("keyseal.desktop"),
                entry.as_bytes(),
            );
        }
        if changed {
            refresh_caches(&data);
        }
    }

    fn refresh_caches(data: &Path) {
        let _ = Command::new("update-mime-database")
            .arg(data.join("mime"))
            .status();
        let _ = Command::new("update-desktop-database")
            .arg(data.join("applications"))
            .status();
        let _ = Command::new("gtk-update-icon-cache")
            .arg("-f")
            .arg("-t")
            .arg(data.join("icons").join("hicolor"))
            .status();
    }

    pub fn unregister(_vault_path: &Path) {
        let Some(data) = data_home() else {
            return;
        };
        let mut targets = vec![
            data.join("mime").join("packages").join("keyseal.xml"),
            data.join("applications").join("keyseal.desktop"),
            data.join("icons")
                .join("hicolor")
                .join("scalable")
                .join("mimetypes")
                .join(format!("{MIME_TYPE}.svg")),
        ];
        for size in ICON_PNG_SIZES {
            let dir = format!("{size}x{size}");
            targets.push(
                data.join("icons")
                    .join("hicolor")
                    .join(&dir)
                    .join("mimetypes")
                    .join(format!("{MIME_TYPE}.png")),
            );
            targets.push(
                data.join("icons")
                    .join("hicolor")
                    .join(&dir)
                    .join("apps")
                    .join("keyseal.png"),
            );
        }
        let mut changed = false;
        for path in targets {
            if fs::remove_file(&path).is_ok() {
                changed = true;
            }
        }
        if changed {
            refresh_caches(&data);
        }
    }

    pub fn decorate_vault(_path: &Path) {}
}

#[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
mod imp {
    use std::path::Path;

    pub fn register() {}
    pub fn decorate_vault(_path: &Path) {}
    pub fn unregister(_vault_path: &Path) {}
}
