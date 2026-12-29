//! Finds newer versions on GitHub, and installs one when the user asks for it.

#[cfg(windows)]
mod install;
#[cfg(windows)]
mod updater;
mod version;

#[cfg(windows)]
pub use install::{file_for, manager, tidy_up};
#[cfg(windows)]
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
            Manager::Scoop => "scoop update auspex",
            Manager::Chocolatey => "choco upgrade auspex",
            Manager::Winget => "winget upgrade auspex",
        }
    }

    /// What to type to remove the program.
    pub fn uninstall(self) -> &'static str {
        match self {
            Manager::Scoop => "scoop uninstall auspex",
            Manager::Chocolatey => "choco uninstall auspex",
            Manager::Winget => "winget uninstall auspex",
        }
    }

    /// Whether it has Auspex take back its changes before it removes the program.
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
    Checking,
    CheckFailed,
    Latest,
    Ready(Version),
    Installing(Version),
}
