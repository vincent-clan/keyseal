use std::env;
use std::path::PathBuf;

/// Directory holding the encrypted vault and non-secret UI preferences.
/// `KEYSEAL_DATA_DIR` overrides the default (useful for tests and
/// portable installs). On Windows, macOS and Linux the default lives in
/// `<home>/Documents/Keyseal`.
pub fn app_data_dir() -> PathBuf {
    if let Some(custom) = env::var_os("KEYSEAL_DATA_DIR") {
        if !custom.is_empty() {
            return PathBuf::from(custom);
        }
    }
    home_dir()
        .map(|home| home.join("Documents").join("Keyseal"))
        .unwrap_or_else(|| PathBuf::from(".keyseal"))
}

pub fn default_vault_path() -> PathBuf {
    app_data_dir().join("vault.keyseal")
}

pub fn config_path() -> PathBuf {
    app_data_dir().join("config.json")
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}
