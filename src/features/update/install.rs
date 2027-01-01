//! Every release on GitHub has the program and a list of checksums.
//!
//! The download waits in Program Files, where only an administrator can change it
//! between the check and its use.

use super::{Manager, Status, Version};
use crate::platform::{download, hash, paths, Machine};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;

const RELEASES: &str = "https://github.com/Zerefez/zervitor/releases";
/// The name of the copy that starts with Windows.
const PROGRAM: &str = "zervitor.exe";

/// The name of the program in a release.
pub fn file_for(windows: Machine) -> &'static str {
    match windows {
        Machine::X64 => "zervitor.exe",
        Machine::X86 => "zervitor-x86.exe",
        Machine::Arm64 => "zervitor-arm64.exe",
    }
}

/// The newest version there is. GitHub redirects "latest" to the page of that version.
pub fn latest() -> Result<Version> {
    let page = download::destination(&format!("{RELEASES}/latest"))?;
    let tag = page.rsplit_once("/tag/v").map(|(_, version)| version.trim());
    tag.and_then(Version::parse).ok_or(Error::other("GitHub did not name a version."))
}

/// What is known before anyone has looked for a newer version.
pub fn first_status() -> Status {
    manager().map_or(Status::Unknown, Status::Managed)
}

/// Who installed this program, if the user did not do it by hand.
pub fn manager() -> Option<Manager> {
    // Both start it through a link.
    manager_of(&std::env::current_exe().and_then(std::fs::canonicalize).ok()?)
}

fn manager_of(program: &Path) -> Option<Manager> {
    /// What Scoop leaves beside a program. The second name is from before version 0.6.
    const OF_SCOOP: [&str; 2] = ["scoop-install.json", "install.json"];
    let folder = program.parent()?;
    if OF_SCOOP.iter().any(|name| folder.join(name).exists()) {
        return Some(Manager::Scoop);
    }
    // Chocolatey keeps the package beside the folder with the program.
    if folder.parent().is_some_and(|folder| folder.join("zervitor.nupkg").exists()) {
        return Some(Manager::Chocolatey);
    }
    let path = program.to_string_lossy().to_lowercase();
    [r"\winget\packages\", r"\winget\links\"].iter().any(|part| path.contains(part)).then_some(Manager::Winget)
}

/// Puts a version in place of this program. It runs from the next start.
pub fn install(version: Version) -> Result<()> {
    let folder = paths::own_folder().ok_or(Error::other("no Program Files folder"))?;
    std::fs::create_dir_all(&folder)?;
    let file = folder.join("update.exe");
    let result =
        fetch(version, &file).and_then(|()| programs()?.iter().try_for_each(|program| replace(program, &file)));
    let _ = std::fs::remove_file(&file);
    result
}

fn fetch(version: Version, file: &Path) -> Result<()> {
    let release = format!("{RELEASES}/download/v{version}");
    let name = file_for(Machine::of_windows());
    let checksums = download::text(&format!("{release}/SHA256SUMS.txt"))?;
    let expected = checksum_of(name, &checksums).ok_or(Error::other("This version has no checksum."))?;
    download::to_file(&format!("{release}/{name}"), file)?;
    if hash::sha256(&std::fs::read(file)?).as_deref() == Some(expected) {
        return Ok(());
    }
    Err(Error::other("The download is not the expected file, so it was not used."))
}

/// Finds a file in the output of `sha256sum`.
fn checksum_of<'a>(name: &str, checksums: &'a str) -> Option<&'a str> {
    let lines = checksums.lines().filter_map(|line| line.split_once(' '));
    lines.into_iter().find(|(_, file)| file.trim_start_matches([' ', '*']) == name).map(|(checksum, _)| checksum)
}

/// This program, and the copy that starts with Windows if there is one.
fn programs() -> Result<Vec<PathBuf>> {
    let current = std::env::current_exe()?;
    let copy = paths::own_folder().map(|folder| folder.join(PROGRAM));
    let copy = copy.filter(|copy| *copy != current && copy.exists());
    Ok(copy.into_iter().chain([current]).collect())
}

/// Windows keeps a running program from being overwritten, but not from being renamed.
fn replace(program: &Path, new: &Path) -> Result<()> {
    let (fresh, old) = (program.with_extension("new"), old(program));
    let result = std::fs::copy(new, &fresh).and_then(|_| std::fs::rename(program, &old)).and_then(|()| {
        std::fs::rename(&fresh, program).inspect_err(|_| {
            let _ = std::fs::rename(&old, program);
        })
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&fresh);
    }
    // Only works for a copy that isn't running. `tidy_up` takes care of the other.
    let _ = std::fs::remove_file(&old);
    result
}

fn old(program: &Path) -> PathBuf {
    program.with_extension("old")
}

/// Deletes the previous version after an update, as soon as it has closed.
pub fn tidy_up() {
    let Some(old) = std::env::current_exe().ok().map(|program| old(&program)).filter(|old| old.exists()) else {
        return;
    };
    std::thread::spawn(move || {
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(500));
            if std::fs::remove_file(&old).is_ok() {
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_right_checksum() {
        let list = "dd44  zervitor-arm64.exe\naa11  zervitor.exe\nbb22  sensor_test.exe\ncc33 *other.exe\n";
        assert_eq!(checksum_of("zervitor.exe", list), Some("aa11"));
        assert_eq!(checksum_of("zervitor-arm64.exe", list), Some("dd44"));
        assert_eq!(checksum_of("sensor_test.exe", list), Some("bb22"));
        assert_eq!(checksum_of("other.exe", list), Some("cc33"));
        assert_eq!(checksum_of("test.exe", list), None);
        assert_eq!(checksum_of("zervitor.exe", "Not Found"), None);
    }

    #[test]
    fn knows_who_installed_a_program() {
        let of = |path| manager_of(Path::new(path));
        assert_eq!(of(r"C:\Users\me\Downloads\zervitor.exe"), None);
        assert_eq!(of(r"C:\Users\me\AppData\Local\Microsoft\WinGet\Links\zervitor.exe"), Some(Manager::Winget));
        assert_eq!(of(r"C:\Program Files\WinGet\Packages\Zerefez.Zervitor_x\zervitor.exe"), Some(Manager::Winget));

        let package = std::env::temp_dir().join(format!("zervitor-manager-{}", std::process::id()));
        let folder = package.join("tools");
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("zervitor.exe");
        assert_eq!(manager_of(&program), None);
        std::fs::write(package.join("zervitor.nupkg"), "").unwrap();
        assert_eq!(manager_of(&program), Some(Manager::Chocolatey));
        std::fs::remove_file(package.join("zervitor.nupkg")).unwrap();
        std::fs::write(folder.join("scoop-install.json"), "{}").unwrap();
        assert_eq!(manager_of(&program), Some(Manager::Scoop));
        std::fs::remove_dir_all(&package).unwrap();
    }

    #[test]
    fn a_program_is_replaced_or_left_as_it_was() {
        let folder = std::env::temp_dir().join(format!("zervitor-update-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (program, new) = (folder.join("program.exe"), folder.join("download"));
        std::fs::write(&program, "one").unwrap();

        assert!(replace(&program, &new).is_err(), "there is no download yet");
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "one");

        std::fs::write(&new, "two").unwrap();
        replace(&program, &new).unwrap();
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "two");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2, "nothing is left behind");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
