//! The files that describe programs to the desktop, for its menu and for what starts when the
//! user signs in: https://specifications.freedesktop.org/desktop-entry-spec/latest/

use super::{paths, sysfs};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopFile {
    pub path: PathBuf,
    /// What the user reads in the menu.
    pub name: String,
    /// The program and its arguments, without the places for files to open.
    pub command: Vec<String>,
    /// Whether it is in the menu. The others are helpers, or only know how to open something.
    pub is_in_menu: bool,
    /// Whether the user or the desktop has switched it off.
    pub is_off: bool,
}

impl DesktopFile {
    pub fn read(path: &Path) -> Option<Self> {
        Self::parse(path, &std::fs::read_to_string(path).ok()?)
    }

    fn parse(path: &Path, text: &str) -> Option<Self> {
        let mut file = DesktopFile { path: path.into(), is_in_menu: true, ..Default::default() };
        let mut is_main_part = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                is_main_part = line == "[Desktop Entry]";
            }
            let Some((key, value)) = line.split_once('=').filter(|_| is_main_part) else { continue };
            let (key, value) = (key.trim_end(), value.trim_start());
            match key {
                "Type" if value != "Application" => return None,
                "Name" => file.name = unescaped(value),
                "Exec" => file.command = command(&unescaped(value)),
                "NoDisplay" if value == "true" => file.is_in_menu = false,
                "Hidden" if value == "true" => file.is_off = true,
                "X-GNOME-Autostart-enabled" if value == "false" => file.is_off = true,
                _ => {}
            }
        }
        file.is_in_menu &= !file.is_off;
        (!file.command.is_empty() || file.is_off).then_some(file)
    }
}

/// Everything in the menu of the desktop. The user's own version of a file counts more than
/// that of the PC.
pub fn all() -> Vec<DesktopFile> {
    let mut seen = std::collections::HashSet::new();
    let mut found = Vec::new();
    for folder in paths::data() {
        for path in inside(&folder.join("applications")) {
            let name = path.strip_prefix(&folder).map(Path::to_path_buf).unwrap_or_default();
            if seen.insert(name) {
                found.extend(DesktopFile::read(&path));
            }
        }
    }
    found
}

/// The files in a folder and in the folders within, which some programs have.
fn inside(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for (name, path) in sysfs::folder(folder) {
        if name.ends_with(".desktop") {
            found.push(path);
        } else if path.is_dir() {
            found.extend(inside(&path));
        }
    }
    found
}

fn unescaped(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut letters = value.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('s') => text.push(' '),
                Some('n') => text.push('\n'),
                Some('t') => text.push('\t'),
                Some('r') => text.push('\r'),
                Some('\\') | None => text.push('\\'),
                Some(other) => text.extend(['\\', other]),
            },
            _ => text.push(letter),
        }
    }
    text
}

/// Splits it as the desktop does. "%f" and the like stand for what the user opens with it.
pub fn command(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut is_quoted = false;
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => {
                is_quoted = !is_quoted;
                word.get_or_insert_default();
            }
            '\\' if is_quoted => word.get_or_insert_default().extend(letters.next()),
            '%' => {
                if letters.next() == Some('%') {
                    word.get_or_insert_default().push('%');
                }
            }
            ' ' | '\t' if !is_quoted => words.extend(word.take()),
            _ => word.get_or_insert_default().push(letter),
        }
    }
    words.extend(word);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Option<DesktopFile> {
        DesktopFile::parse(Path::new("/a.desktop"), &format!("[Desktop Entry]\n{text}"))
    }

    #[test]
    fn commands_are_split_as_the_desktop_does_it() {
        assert_eq!(command("music %U"), ["music"]);
        assert_eq!(
            command(r#""/opt/My App/run" --now "a \"b\" \$c" 100%%"#),
            ["/opt/My App/run", "--now", r#"a "b" $c"#, "100%"]
        );
        assert_eq!(command(r#"env A=1 "" x"#), ["env", "A=1", "", "x"]);
        assert!(command("  ").is_empty());
    }

    #[test]
    fn only_the_first_part_describes_the_program() {
        let file = parse("Type=Application\nName=Music\nName[de]=Musik\nExec=music %U\n[Desktop Action new]\nName=New\nExec=music -n\n");
        let file = file.unwrap();
        assert_eq!((file.name.as_str(), &file.command[..]), ("Music", &["music".to_string()][..]));
        assert!(file.is_in_menu && !file.is_off);
    }

    #[test]
    fn what_is_hidden_or_off_is_known() {
        assert!(!parse("Name=A\nExec=a\nNoDisplay=true").unwrap().is_in_menu);
        assert!(parse("Hidden=true").unwrap().is_off);
        assert!(parse("Exec=a\nX-GNOME-Autostart-enabled=false").unwrap().is_off);
        assert_eq!(parse("Type=Link\nURL=x"), None);
        assert_eq!(parse("Type=Application\nName=A"), None, "there is nothing to start");
    }
}
