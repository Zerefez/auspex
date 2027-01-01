use std::path::PathBuf;

pub fn home() -> Option<PathBuf> {
    absolute("HOME")
}

/// Where programs keep what the user chose.
pub fn config() -> Option<PathBuf> {
    absolute("XDG_CONFIG_HOME").or_else(|| Some(home()?.join(".config")))
}

/// The rules for these say to ignore anything else.
fn absolute(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).map(PathBuf::from).filter(|path| path.is_absolute())
}
