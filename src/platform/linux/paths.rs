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

/// Where programs keep what lasts until the user signs out.
pub fn runtime() -> Option<PathBuf> {
    absolute("XDG_RUNTIME_DIR")
}

/// Where programs put what belongs to this user.
pub fn own_data() -> Option<PathBuf> {
    absolute("XDG_DATA_HOME").or_else(|| Some(home()?.join(".local/share")))
}

/// Where the programs of this PC are described, the user's own first.
pub fn data() -> Vec<PathBuf> {
    own_data().into_iter().chain(listed("XDG_DATA_DIRS", "/usr/local/share:/usr/share")).collect()
}

/// Where settings for all users are.
pub fn common_config() -> Vec<PathBuf> {
    listed("XDG_CONFIG_DIRS", "/etc/xdg")
}

/// Where to look for a program that is only given by its name.
pub fn programs() -> Vec<PathBuf> {
    listed("PATH", "/usr/local/bin:/usr/bin:/bin")
}

fn listed(variable: &str, otherwise: &str) -> Vec<PathBuf> {
    let folders = std::env::var_os(variable).filter(|folders| !folders.is_empty());
    std::env::split_paths(&folders.unwrap_or(otherwise.into())).filter(|path| path.is_absolute()).collect()
}
