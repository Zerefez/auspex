//! Takes over from Auspex, as this program was called up to version 0.5.1.
//!
//! What the user chose, the programs they closed and the start with Windows go on under the
//! new name. Auspex must not be uninstalled for that: it would let closed programs start with
//! Windows again.

use super::files;
use super::uninstall::{is_same, quit_other, remove};
use crate::features::startup;
use crate::platform::{file_info, paths};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

/// Of its folders, its task and its window.
const NAME: &str = "auspex";
const PROGRAM: &str = "auspex.exe";
/// What it may have left beside its program.
const LEFTOVERS: [&str; 4] = ["auspex.new", "auspex.old", "update.exe", "PawnIO_setup.exe"];

/// Closes Auspex and moves its files. Has to work before anything reads or writes the new ones.
pub fn take_files() -> Result<()> {
    let old_folder = old_folder()?;
    let old_settings = paths::local_app_data().unwrap_or_default().join(NAME).join("settings.txt");
    let book = files::programs().ok_or(Error::other("no Program Files folder"))?;
    let old_book = old_folder.join(book.file_name().unwrap_or_default());
    let is_here = old_settings.exists() || old_book.exists() || is_ours(&old_folder.join(PROGRAM));
    if !is_here {
        return Ok(());
    }
    let _only_copy = quit_other(NAME, "Auspex")?;
    move_file(&old_book, &book)?;
    move_file(&old_settings, &files::settings())?;
    remove_if_empty(old_settings.parent());
    Ok(())
}

/// Starts with Windows in its place, and removes its program. What can't go yet, since it is
/// this very file, goes at a later start.
pub fn take_start() -> Result<()> {
    let folder = old_folder()?;
    let program = folder.join(PROGRAM);
    if is_ours(&program) {
        startup::replace(NAME, &program)?;
        remove_program(&folder, &std::env::current_exe()?);
    }
    remove_if_empty(Some(&folder));
    Ok(())
}

fn old_folder() -> Result<PathBuf> {
    paths::program_files().map(|folder| folder.join(NAME)).ok_or(Error::other("no Program Files folder"))
}

/// Other makers have a program of that name too.
fn is_ours(program: &Path) -> bool {
    file_info::read(&program.to_string_lossy()).maker == "Zerefez"
}

/// Never over a file that is there: that one is newer.
fn move_file(old: &Path, new: &Path) -> Result<()> {
    if !old.exists() || new.exists() {
        return Ok(());
    }
    if let Some(folder) = new.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::rename(old, new).map_err(|why| Error::other(format!("{}: {why}", old.display())))
}

/// The program goes last. As long as it is there, the next start tries again.
fn remove_program(folder: &Path, running: &Path) {
    let program = folder.join(PROGRAM);
    if !is_same(&program, running) {
        let all = LEFTOVERS.iter().map(|name| folder.join(name)).chain([program]);
        let _ = all.into_iter().try_for_each(|file| remove(&file));
    }
}

/// Another user of this PC may still have files in there.
fn remove_if_empty(folder: Option<&Path>) {
    let _ = folder.map(std::fs::remove_dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("zervitor-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_file_moves_once_and_never_over_a_newer_one() {
        let folder = folder("move");
        let (old, new) = (folder.join("old.txt"), folder.join("new").join("file.txt"));
        move_file(&old, &new).unwrap();
        assert!(!new.exists(), "there was nothing to move");

        fs::write(&old, "one").unwrap();
        move_file(&old, &new).unwrap();
        assert!(!old.exists(), "a second list of closed programs could undo the first");
        assert_eq!(fs::read_to_string(&new).unwrap(), "one");

        fs::write(&old, "two").unwrap();
        move_file(&old, &new).unwrap();
        assert_eq!(fs::read_to_string(&new).unwrap(), "one");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_program_goes_but_nothing_of_others() {
        let folder = folder("leftovers");
        for name in LEFTOVERS.into_iter().chain([PROGRAM, "programs-other.txt"]) {
            fs::write(folder.join(name), "").unwrap();
        }
        remove_program(&folder, &folder.join(PROGRAM));
        assert!(folder.join(PROGRAM).exists(), "it is running");

        remove_program(&folder, Path::new("other.exe"));
        remove_if_empty(Some(&folder));
        let left: Vec<_> = fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(left, ["programs-other.txt"]);
        fs::remove_file(folder.join("programs-other.txt")).unwrap();
        remove_if_empty(Some(&folder));
        assert!(!folder.exists());
    }

    #[test]
    fn a_program_of_someone_else_is_not_ours() {
        assert!(!is_ours(&paths::system_folder().join("cmd.exe")));
        assert!(!is_ours(Path::new(r"C:\no such folder\auspex.exe")));
    }
}
