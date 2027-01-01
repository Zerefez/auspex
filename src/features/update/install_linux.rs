//! Only replaces a program that the user has downloaded. One from a package is updated together
//! with everything else on the PC.

use super::release::fetch;
use super::{Status, Version};
use crate::platform::{paths, process};
use std::io::{Error, Result};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The name of the program in a release, which has none for other processors.
const FILE: Option<&str> = if cfg!(target_arch = "x86_64") { Some("zervitor-linux-x64") } else { None };

/// The file of this program, if the user has put it there and no package manager.
pub fn own_program() -> Option<PathBuf> {
    let program = process::own_file().ok()?;
    program.starts_with(paths::home()?).then_some(program)
}

/// What is known before anyone has looked for a newer version.
pub fn first_status() -> Status {
    if FILE.is_some() && own_program().is_some() {
        Status::Unknown
    } else {
        Status::ByHand
    }
}

/// Puts a version in place of this program. It runs from the next start.
pub fn install(version: Version) -> Result<()> {
    let name = FILE.ok_or(Error::other("There is no version for this processor."))?;
    let program = own_program().ok_or(Error::other("Zervitor was installed with something else."))?;
    replace(&program, |file| fetch(version, name, file))
}

/// `fetch` puts the new one into a file beside the program. Linux lets that take its place while
/// the old one runs.
fn replace(program: &Path, fetch: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    const FOR_ALL_TO_RUN: u32 = 0o755;
    let new = program.with_extension("new");
    let result = fetch(&new)
        .and_then(|()| std::fs::set_permissions(&new, PermissionsExt::from_mode(FOR_ALL_TO_RUN)))
        .and_then(|()| std::fs::rename(&new, program));
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sysfs::Sample;

    #[test]
    fn a_program_is_replaced_or_left_as_it_was() {
        let sample = Sample::new(&[("zervitor", "one")]);
        let program = sample.path().join("zervitor");
        let half = |file: &Path| std::fs::write(file, "tw").and(Err(Error::other("no network")));
        assert!(replace(&program, half).is_err());
        assert_eq!(std::fs::read_to_string(&program).unwrap().trim(), "one");

        replace(&program, |file| std::fs::write(file, "two")).unwrap();
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "two");
        assert_eq!(std::fs::metadata(&program).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(std::fs::read_dir(sample.path()).unwrap().count(), 1, "nothing is left behind");
    }
}
