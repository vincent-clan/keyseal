use std::env;
use std::path::PathBuf;

/// Directory holding the encrypted vault and non-secret UI preferences.
/// `KEYSEAL_DATA_DIR` overrides the platform default (useful for tests and
/// portable installs).
pub fn app_data_dir() -> PathBuf {
    if let Some(custom) = env::var_os("KEYSEAL_DATA_DIR") {
        if !custom.is_empty() {
            return PathBuf::from(custom);
        }
    }
    platform_data_dir()
}

pub fn default_vault_path() -> PathBuf {
    app_data_dir().join("vault.keyseal")
}

pub fn config_path() -> PathBuf {
    app_data_dir().join("config.json")
}

#[cfg(target_os = "windows")]
fn platform_data_dir() -> PathBuf {
    if let Some(appdata) = env::var_os("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("Keyseal");
        }
    }
    home_dir()
        .map(|home| home.join("AppData").join("Roaming").join("Keyseal"))
        .unwrap_or_else(|| PathBuf::from(".keyseal"))
}

#[cfg(target_os = "macos")]
fn platform_data_dir() -> PathBuf {
    home_dir()
        .map(|home| {
            home.join("Library")
                .join("Application Support")
                .join("Keyseal")
        })
        .unwrap_or_else(|| PathBuf::from(".keyseal"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_data_dir() -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("keyseal");
        }
    }
    home_dir()
        .map(|home| home.join(".local").join("share").join("keyseal"))
        .unwrap_or_else(|| PathBuf::from(".keyseal"))
}

#[cfg(not(any(unix, target_os = "windows")))]
fn platform_data_dir() -> PathBuf {
    home_dir()
        .map(|home| home.join(".keyseal"))
        .unwrap_or_else(|| PathBuf::from(".keyseal"))
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}
