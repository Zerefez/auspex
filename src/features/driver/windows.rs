//! Installs PawnIO, the driver behind the CPU and motherboard sensors.
//!
//! The installer comes from PawnIO's own release page and runs only if it is exactly
//! the file below. It waits in Program Files, where only an administrator can change
//! it between the check and the start.

use crate::platform::{download, hash, paths, PawnIo};
use std::io::{Error, Result};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::thread::JoinHandle;

/// To move to a newer version, change both. The checksum is on the release page.
const INSTALLER: &str = "https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe";
const SHA256: &str = "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032";

/// The temperature of the CPU and most fans can't be read without it.
pub const IS_NEEDED: bool = true;

pub fn is_possible() -> bool {
    PawnIo::is_possible()
}

pub fn is_installed() -> bool {
    PawnIo::is_installed()
}

/// Takes a while, so it runs on its own thread and calls `on_done` at the end.
pub fn install(on_done: impl FnOnce() + Send + 'static) -> JoinHandle<Result<()>> {
    std::thread::spawn(move || {
        let result = download_and_run();
        on_done();
        result
    })
}

fn download_and_run() -> Result<()> {
    let folder = paths::own_folder().ok_or(Error::other("no Program Files folder"))?;
    std::fs::create_dir_all(&folder)?;
    let file = folder.join("PawnIO_setup.exe");
    let result = download::to_file(INSTALLER, &file).and_then(|()| check(&file)).and_then(|()| run_installer(&file));
    let _ = std::fs::remove_file(&file);
    result
}

fn check(file: &Path) -> Result<()> {
    if hash::sha256(&std::fs::read(file)?).as_deref() == Some(SHA256) {
        return Ok(());
    }
    Err(Error::other("The download is not the expected file, so it was not started."))
}

fn run_installer(file: &Path) -> Result<()> {
    const RESTART_NEEDED: i32 = 3010;
    const NO_WINDOW: u32 = 0x0800_0000;
    match Command::new(file).args(["-install", "-silent"]).creation_flags(NO_WINDOW).output()?.status.code() {
        Some(0) => Ok(()),
        Some(RESTART_NEEDED) => Err(Error::other("PawnIO is installed, but Windows has to restart first.")),
        code => Err(Error::other(format!("Its installer stopped with code {}.", code.unwrap_or(-1)))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_file_is_refused() {
        let file = std::env::temp_dir().join(format!("zervitor-check-{}", std::process::id()));
        std::fs::write(&file, "something else").unwrap();
        let result = check(&file);
        std::fs::remove_file(&file).unwrap();
        assert!(result.is_err());
    }
}
