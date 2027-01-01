//! Finds newer versions on GitHub, and installs one when the user asks for it.

#[cfg_attr(target_os = "linux", path = "install_linux.rs")]
mod install;
mod release;
mod updater;
mod version;

#[cfg(target_os = "linux")]
pub use install::own_program;
#[cfg(windows)]
pub use install::{file_for, manager, tidy_up};
pub use updater::Updater;
pub use version::Version;

/// Installed this program, and has to update it too: it would not recognize a changed file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manager {
    Scoop,
    Chocolatey,
    Winget,
}

impl Manager {
    /// What to type for a newer version.
    pub fn command(self) -> &'static str {
        match self {
            Manager::Scoop => "scoop update zervitor",
            Manager::Chocolatey => "choco upgrade zervitor",
            Manager::Winget => "winget upgrade zervitor",
        }
    }

    /// What to type to remove the program.
    pub fn uninstall(self) -> &'static str {
        match self {
            Manager::Scoop => "scoop uninstall zervitor",
            Manager::Chocolatey => "choco uninstall zervitor",
            Manager::Winget => "winget uninstall zervitor",
        }
    }

    /// Whether it has Zervitor take back its changes before it removes the program.
    pub fn uninstalls_all(self) -> bool {
        match self {
            Manager::Scoop | Manager::Chocolatey => true,
            Manager::Winget => false,
        }
    }
}

/// What is known about newer versions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Unknown,
    /// Newer versions come from elsewhere.
    Managed(Manager),
    /// The user has to look for them, on the page with all versions.
    ByHand,
    Checking,
    CheckFailed,
    Latest,
    Ready(Version),
    Installing(Version),
}
