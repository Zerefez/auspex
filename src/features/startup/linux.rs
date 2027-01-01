//! Uses a file in the autostart folder, which every desktop knows:
//! https://specifications.freedesktop.org/autostart-spec/latest/

use crate::platform::{paths, process};
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

pub(super) fn autostart_file() -> Result<PathBuf> {
    let folder = paths::config().ok_or(Error::other("no home folder"))?;
    Ok(folder.join("autostart").join("zervitor.desktop"))
}

/// Some desktops keep the file and mark it when the user switches it off there.
pub fn is_enabled() -> bool {
    autostart_file().and_then(std::fs::read_to_string).is_ok_and(|text| is_on(&text))
}

fn is_on(text: &str) -> bool {
    let off = ["Hidden=true", "X-GNOME-Autostart-enabled=false"];
    !text.lines().any(|line| off.contains(&line.trim()))
}

pub fn enable() -> Result<()> {
    let file = autostart_file()?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, entry(&process::own_file()?)?)
}

pub fn disable() -> Result<()> {
    match std::fs::remove_file(autostart_file()?) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

/// The part that the menu of the desktop needs too.
pub(super) fn entry(program: &Path) -> Result<String> {
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Zervitor\nComment=System monitor in the screen edge\n\
         Icon=zervitor\nExec={}\nTerminal=false\n",
        quoted(text_of(program)?)
    ))
}

pub(super) fn text_of(program: &Path) -> Result<&str> {
    let text = program.to_str().filter(|path| !path.contains(char::is_control));
    text.ok_or(Error::other("The folder of Zervitor has a name that can't be used here."))
}

/// The rules for `Exec` come on top of those for any text in such a file, which is why a
/// backslash becomes four.
fn quoted(path: &str) -> String {
    let mut text = String::from("\"");
    for letter in path.chars() {
        match letter {
            '\\' => text.push_str(r"\\\\"),
            '"' | '`' | '$' => text.extend([r"\\", letter.encode_utf8(&mut [0; 4])]),
            '%' => text.push_str("%%"),
            _ => text.push(letter),
        }
    }
    text + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_folder_can_be_started_from() {
        assert_eq!(quoted("/home/me/My Apps/zervitor"), r#""/home/me/My Apps/zervitor""#);
        assert_eq!(quoted("/a/100%/$x"), r#""/a/100%%/\\$x""#);
        assert_eq!(quoted(r"/a\b"), r#""/a\\\\b""#);
        assert!(entry(Path::new("/a\nExec=other")).is_err());
    }

    #[test]
    fn the_desktop_can_switch_it_off_too() {
        let entry = entry(Path::new("/usr/bin/zervitor")).unwrap();
        assert!(entry.contains("\nExec=\"/usr/bin/zervitor\"\n"), "{entry}");
        assert!(is_on(&entry));
        assert!(!is_on(&format!("{entry}Hidden=true\n")));
        assert!(!is_on(&format!("{entry}X-GNOME-Autostart-enabled=false\n")));
    }
}
