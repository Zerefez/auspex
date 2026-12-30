//! Takes back what Zervitor changed on this PC, and removes it.
//!
//! The widget starts this program once more for that, and ends. Nothing can then change a
//! file again, and Windows has woken every paused program. Scoop and Chocolatey start it the
//! same way.

use super::files;
use super::window::NAME;
use crate::features::update::{self, Manager};
use crate::features::{driver, programs, startup};
use crate::platform::{paths, process, windows, Handle};
use std::io::{Error, ErrorKind, Result};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// How to start this program to uninstall it.
pub const ARGUMENT: &str = "--uninstall";

/// What Zervitor may have put into its folder in Program Files, besides the user's choices.
const OWN_FILES: [&str; 5] = ["zervitor.exe", "zervitor.new", "zervitor.old", "update.exe", "PawnIO_setup.exe"];

pub fn is_asked_for() -> bool {
    std::env::args_os().nth(1).is_some_and(|argument| argument == ARGUMENT)
}

/// `say` tells the user what is left to do, and waits until that is read. A tool
/// that uninstalls all of Zervitor talks to the user itself.
pub fn run(say: impl FnOnce(&str)) -> Result<()> {
    // Keeps Zervitor from being started in the meantime.
    let _only_copy = quit_other(NAME, "Zervitor")?;
    programs::start_all_with_windows(files::programs());
    if startup::is_enabled() {
        startup::disable()?;
    }
    let program = std::env::current_exe()?;
    let folder = paths::own_folder().ok_or(Error::other("no Program Files folder"))?;
    remove_files(&program, &folder)?;
    let manager = update::manager();
    if !manager.is_some_and(Manager::uninstalls_all) {
        say(&goodbye(manager, program.starts_with(&folder)));
    }
    if manager.is_none() {
        // This program has to end right after that.
        remove_after_end(&program, &folder)?;
    }
    Ok(())
}

/// Waits until no other copy runs, and holds the name so that none can start.
pub fn quit_other(name: &str, title: &str) -> Result<Handle> {
    windows::close(name);
    for _ in 0..40 {
        if let Some(only_copy) = process::claim_name(name) {
            return Ok(only_copy);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(Error::other(format!("{title} is still running. Quit it, then try again.")))
}

/// Everything but this program itself. Folders only go once they are empty: another user of
/// this PC may have closed programs too.
fn remove_files(program: &Path, folder: &Path) -> Result<()> {
    let settings = files::settings();
    let choices = files::programs().into_iter().flat_map(|file| [file.with_extension("new"), file]);
    let own = OWN_FILES.iter().map(|name| folder.join(name)).chain(choices);
    let beside = [program.with_extension("old"), settings.clone()];
    own.chain(beside).filter(|file| !is_same(file, program)).try_for_each(|file| remove(&file))?;
    for folder in [Some(folder), settings.parent()].into_iter().flatten() {
        let _ = std::fs::remove_dir(folder);
    }
    Ok(())
}

pub fn is_same(one: &Path, other: &Path) -> bool {
    let real = |path: &Path| -> Option<PathBuf> { std::fs::canonicalize(path).ok() };
    real(one).is_some_and(|one| Some(one) == real(other))
}

/// A program that has just ended can hold on to its file for a moment.
pub fn remove(file: &Path) -> Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::remove_file(file) {
            Err(why) if why.kind() == ErrorKind::NotFound => return Ok(()),
            Err(_) if tries < 12 => tries += 1,
            Err(why) => return Err(Error::other(format!("{}: {why}", file.display()))),
            Ok(()) => return Ok(()),
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Windows does not delete a program while it runs, so its command line does that afterwards.
/// It gets the paths as variables, since it would read some signs in them as commands.
fn remove_after_end(program: &Path, folder: &Path) -> Result<()> {
    const NO_WINDOW: u32 = 0x0800_0000;
    /// Tries once a second, for a minute. `ping` is how to wait there.
    const COMMANDS: &str = r#"/d /v:on /c for /l %i in (1,1,60) do if exist "!ZERVITOR!" (del /f /q "!ZERVITOR!" & ping -n 2 127.0.0.1) else (rd "!ZERVITOR_FOLDER!" & exit)"#;
    let system = paths::system_folder();
    Command::new(system.join("cmd.exe"))
        .raw_arg(COMMANDS)
        .env("ZERVITOR", program)
        .env("ZERVITOR_FOLDER", folder)
        // The folder that it runs in can't be deleted.
        .current_dir(system)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map(drop)
}

fn goodbye(manager: Option<Manager>, was_copy: bool) -> String {
    let mut lines = vec!["Zervitor is uninstalled.".to_string()];
    if let Some(manager) = manager {
        lines.push(format!("To remove the program itself too, type:\n{}", manager.uninstall()));
    } else if was_copy {
        lines.push("You can now delete the file that you downloaded.".into());
    }
    if driver::is_installed() {
        lines.push(
            "The driver PawnIO stays, since other tools may use it. You can remove it in Windows, under Installed apps."
                .into(),
        );
    }
    lines.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_goes_after_its_end_whatever_its_name() {
        let folder = std::env::temp_dir().join(format!("zervitor 100%PATH% & (!a!) ^ {}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (program, other) = (folder.join("one & two.exe"), folder.join("other.txt"));
        std::fs::write(&program, "").unwrap();
        std::fs::write(&other, "").unwrap();
        let wait_for = |path: &Path| {
            (0..100).any(|_| {
                std::thread::sleep(Duration::from_millis(100));
                !path.exists()
            })
        };

        remove_after_end(&program, &folder).unwrap();
        assert!(wait_for(&program));
        std::thread::sleep(Duration::from_millis(2000));
        assert!(other.exists(), "a folder that is still in use stays");

        std::fs::remove_file(&other).unwrap();
        remove_after_end(&program, &folder).unwrap();
        assert!(wait_for(&folder));
    }

    #[test]
    fn what_is_gone_is_fine_and_what_is_in_use_is_not() {
        let file = std::env::temp_dir().join(format!("zervitor-remove-{}", std::process::id()));
        remove(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(remove(&file).is_err(), "a folder is not a file");
        std::fs::remove_dir(&file).unwrap();
    }
}
