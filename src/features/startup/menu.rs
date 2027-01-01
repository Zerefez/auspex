//! Zervitor in the menu of the desktop, so that nobody needs a terminal to open it again. A
//! package would bring these files along. A program that the user has just downloaded writes
//! them itself.

use super::linux::{autostart_file, entry, text_of};
use crate::platform::desktop_file::DesktopFile;
use crate::platform::paths;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// Drawn by `cargo run --example icon`, in the size that its folder says.
const ICON: &[u8] = include_bytes!("../../../packaging/chocolatey/icon.png");

/// Given to a program that the user has opened from the menu, and wants to see.
pub const OPEN: &str = "--open";

struct Files {
    entry: PathBuf,
    icon: PathBuf,
}

fn files() -> Result<Files> {
    let data = paths::own_data().ok_or(Error::other("no home folder"))?;
    Ok(Files {
        entry: data.join("applications/zervitor.desktop"),
        icon: data.join("icons/hicolor/256x256/apps/zervitor.png"),
    })
}

/// Puts `program` into the menu. If the user has moved it, the menu and the start at sign-in
/// learn where it is now.
pub fn add_to_menu(program: &Path) -> Result<()> {
    let files = files()?;
    if !files.icon.exists() {
        write(&files.icon, ICON)?;
    }
    if files.entry.exists() {
        follow(&files.entry, &menu_entry(program)?)?;
    } else {
        write(&files.entry, menu_entry(program)?.as_bytes())?;
    }
    follow(&autostart_file()?, &entry(program)?)
}

pub fn remove_from_menu() -> Result<()> {
    let files = files()?;
    [files.entry, files.icon].iter().try_for_each(|file| match std::fs::remove_file(file) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    })
}

fn write(file: &Path, content: &[u8]) -> Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, content)
}

fn menu_entry(program: &Path) -> Result<String> {
    let entry = entry(program)?;
    let exec = entry.lines().find(|line| line.starts_with("Exec=")).unwrap_or_default();
    // With `TryExec`, the desktop hides the entry once the program is gone.
    Ok(format!(
        "{}TryExec={}\nCategories=System;Monitor;\n\
         Keywords=CPU;GPU;RAM;memory;temperature;fan;power;monitor;\nStartupNotify=false\n",
        entry.replace(exec, &format!("{exec} {OPEN}")),
        text_of(program)?.replace('\\', r"\\")
    ))
}

/// Only if the file starts a program that is no longer there. Everything else in it stays,
/// since the user or the desktop may have changed it.
fn follow(file: &Path, new: &str) -> Result<()> {
    let is_gone = |old: &String| Path::new(old).is_absolute() && !Path::new(old).exists();
    let known = DesktopFile::read(file);
    if known.as_ref().and_then(|known| known.command.first()).is_some_and(is_gone) {
        let moved = moved(&std::fs::read_to_string(file)?, new);
        std::fs::write(file, moved)?;
    }
    Ok(())
}

/// `old` with the lines from `new` that name the program.
fn moved(old: &str, new: &str) -> String {
    let current = |line: &str| {
        let key = ["Exec=", "TryExec="].into_iter().find(|key| line.starts_with(key))?;
        new.lines().find(|line| line.starts_with(key))
    };
    old.lines().map(|line| current(line).unwrap_or(line)).flat_map(|line| [line, "\n"]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sysfs::Sample;

    #[test]
    fn a_moved_program_keeps_what_was_chosen_for_it() {
        let old = menu_entry(Path::new("/gone/zervitor")).unwrap() + "Hidden=true\n";
        let sample = Sample::new(&[("zervitor.desktop", old.trim_end()), ("new", "")]);
        let (file, program) = (sample.path().join("zervitor.desktop"), sample.path().join("new"));
        follow(&file, &menu_entry(&program).unwrap()).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, menu_entry(&program).unwrap() + "Hidden=true\n");
        // It is there now, so another copy changes nothing.
        follow(&file, &text.replace("new", "other")).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }

    #[test]
    fn nothing_is_made_for_what_is_off() {
        let sample = Sample::new(&[("other", "")]);
        let file = sample.path().join("autostart.desktop");
        follow(&file, "").unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn the_desktop_understands_the_entry() {
        let sample =
            Sample::new(&[("a.desktop", menu_entry(Path::new("/home/me/My Apps/zervitor")).unwrap().trim_end())]);
        let entry = DesktopFile::read(&sample.path().join("a.desktop")).unwrap();
        assert!(entry.is_in_menu);
        assert_eq!(
            (entry.name.as_str(), entry.command),
            ("Zervitor", vec!["/home/me/My Apps/zervitor".to_string(), OPEN.to_string()])
        );
    }
}
