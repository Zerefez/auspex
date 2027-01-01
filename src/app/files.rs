//! Where Zervitor keeps what the user chose.

use crate::platform::paths;
use std::path::PathBuf;

pub fn settings() -> PathBuf {
    #[cfg(windows)]
    let folder = paths::local_app_data();
    #[cfg(target_os = "linux")]
    let folder = paths::config();
    folder.unwrap_or_default().join("zervitor").join("settings.txt")
}

/// What the user picked for each program. Zervitor acts on it as an administrator, so nobody
/// else may change it.
#[cfg(windows)]
pub fn programs() -> Option<PathBuf> {
    Some(paths::own_folder()?.join(format!("programs-{}.txt", paths::user()?)))
}

#[cfg(target_os = "linux")]
pub fn programs() -> Option<PathBuf> {
    Some(paths::config()?.join("zervitor").join("programs.txt"))
}
