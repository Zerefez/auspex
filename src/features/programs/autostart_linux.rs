//! What starts programs when the user signs in, and how to switch that off. It works the way
//! the settings of a desktop do it, so it shows there too, and can be switched on again there:
//! https://specifications.freedesktop.org/autostart-spec/latest/

use super::identity_linux::{of_command, starts};
use crate::platform::desktop_file::DesktopFile;
use crate::platform::{paths, sysfs};
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// A file of this name in the folder of the user counts instead of the one for everyone.
const OFF: &str = "[Desktop Entry]\nType=Application\nHidden=true\n";
const OFF_LINE: &str = "Hidden=true";

/// Where the desktop looks for what to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The folder of the user.
    User,
    /// That of the PC, for all users.
    Pc,
}

impl Place {
    pub const ALL: [Place; 2] = [Place::User, Place::Pc];

    /// For the file with the user's choices.
    pub fn name(self) -> &'static str {
        match self {
            Place::User => "user",
            Place::Pc => "pc",
        }
    }
}

/// Something that starts when the user signs in.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub place: Place,
    pub name: String,
    /// The file of the user as it was before. Nothing if there was none.
    pub note: Vec<u8>,
}

/// What is known of a program, to find the entries that start it once it has ended.
#[derive(Clone, Debug, Default)]
pub struct Traces {
    /// The paths that stand for what it ran.
    pub own: Vec<String>,
    pub makers: Vec<String>,
    /// The same for everything else that ran.
    pub others: Vec<String>,
}

fn user_folder() -> Option<PathBuf> {
    Some(paths::config()?.join("autostart"))
}

/// Every entry that starts this program and is switched on.
pub fn find(program: &Traces) -> Vec<Entry> {
    let pc = paths::common_config().into_iter().map(|folder| folder.join("autostart")).collect::<Vec<_>>();
    user_folder().map(|user| find_in(&user, &pc, program)).unwrap_or_default()
}

fn find_in(user: &Path, pc: &[PathBuf], program: &Traces) -> Vec<Entry> {
    let is_of_it = |file: &DesktopFile| {
        let start = of_command(&file.command);
        !file.is_off && start.is_some_and(|start| program.own.iter().any(|path| starts(&start, path)))
    };
    let mut found: Vec<Entry> = Vec::new();
    let mut seen = Vec::new();
    for (place, folder) in std::iter::once((Place::User, user)).chain(pc.iter().map(|folder| (Place::Pc, &**folder))) {
        for (name, path) in sysfs::folder(folder) {
            // The first one of a name counts. Neither a tab nor a line end could be read back.
            if !name.ends_with(".desktop") || name.contains(char::is_control) || seen.contains(&name) {
                continue;
            }
            if DesktopFile::read(&path).as_ref().is_some_and(is_of_it) {
                let note = if place == Place::User { std::fs::read(&path).unwrap_or_default() } else { Vec::new() };
                found.push(Entry { place, name: name.clone(), note });
            }
            seen.push(name);
        }
    }
    found
}

impl Entry {
    pub fn is_same(&self, other: &Entry) -> bool {
        self.place == other.place && self.name == other.name
    }

    pub fn switch_off(&self) -> Result<()> {
        self.switch_off_in(&user_folder().ok_or(Error::from(ErrorKind::NotFound))?)
    }

    pub fn switch_on(&self) -> Result<()> {
        self.switch_on_in(&user_folder().ok_or(Error::from(ErrorKind::NotFound))?)
    }

    fn switch_off_in(&self, folder: &Path) -> Result<()> {
        std::fs::create_dir_all(folder)?;
        std::fs::write(folder.join(&self.name), self.off())
    }

    /// Only if it is as `switch_off` has left it. Otherwise the user or the program has changed
    /// it since, and that counts.
    fn switch_on_in(&self, folder: &Path) -> Result<()> {
        let file = folder.join(&self.name);
        if std::fs::read(&file)? != self.off() {
            return Ok(());
        }
        match self.place {
            Place::User => std::fs::write(file, &self.note),
            Place::Pc => std::fs::remove_file(file),
        }
    }

    /// The same file, with a line that switches it off.
    fn off(&self) -> Vec<u8> {
        const MAIN_PART: &str = "[Desktop Entry]";
        let text = String::from_utf8_lossy(&self.note);
        if self.place == Place::Pc || !text.contains(MAIN_PART) {
            return OFF.into();
        }
        text.replacen(MAIN_PART, &format!("{MAIN_PART}\n{OFF_LINE}"), 1).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sysfs::Sample;

    const MUSIC: &str = "[Desktop Entry]\nType=Application\nName=Music\nExec=/bin/sh /opt/music/music --hidden";

    fn names(entries: &[Entry]) -> Vec<(Place, &str)> {
        entries.iter().map(|entry| (entry.place, entry.name.as_str())).collect()
    }

    #[test]
    fn a_program_is_switched_off_and_on_again() {
        let sample = Sample::new(&[
            ("user/music.desktop", MUSIC),
            ("user/other.desktop", "[Desktop Entry]\nExec=/bin/sh /opt/other/other"),
            ("pc/music.desktop", MUSIC),
            ("pc/music-helper.desktop", MUSIC),
            ("pc/off.desktop", &format!("{MUSIC}\nHidden=true")),
        ]);
        let (user, pc) = (sample.path().join("user"), [sample.path().join("pc")]);
        let program = Traces { own: vec!["/opt/music/music".into()], ..Default::default() };
        let found = find_in(&user, &pc, &program);
        assert_eq!(names(&found), [(Place::User, "music.desktop"), (Place::Pc, "music-helper.desktop")]);

        let before = std::fs::read(user.join("music.desktop")).unwrap();
        found.iter().for_each(|entry| entry.switch_off_in(&user).unwrap());
        assert!(find_in(&user, &pc, &program).is_empty());
        found.iter().for_each(|entry| entry.switch_on_in(&user).unwrap());
        assert_eq!(std::fs::read(user.join("music.desktop")).unwrap(), before);
        assert!(!user.join("music-helper.desktop").exists());
        assert_eq!(find_in(&user, &pc, &program), found);
    }

    #[test]
    fn what_was_changed_since_stays_as_it_is() {
        let sample = Sample::new(&[("user/music.desktop", MUSIC)]);
        let user = sample.path().join("user");
        let program = Traces { own: vec!["/opt/music/music".into()], ..Default::default() };
        let entry = find_in(&user, &[], &program).remove(0);
        entry.switch_off_in(&user).unwrap();
        sample.write("user/music.desktop", "[Desktop Entry]\nExec=/opt/music/new");
        entry.switch_on_in(&user).unwrap();
        assert!(std::fs::read_to_string(user.join("music.desktop")).unwrap().contains("new"));
    }
}
