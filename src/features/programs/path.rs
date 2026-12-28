//! What the path of a program says about it. All paths here are in lower case.

const WINDOWS_STORE: &str = r"\windowsapps\";
const STEAM: &str = r"\steamapps\common\";
/// Folders where a store keeps its programs, one folder for each.
const LIBRARIES: [&str; 2] = [WINDOWS_STORE, STEAM];

/// Folders that many unrelated programs share.
const SHARED: [&str; 13] = [
    "program files",
    "program files (x86)",
    "common files",
    "programdata",
    "windows",
    "local",
    "locallow",
    "roaming",
    "programs",
    "downloads",
    "desktop",
    "documents",
    "startup",
];

/// Folders within a program's own, for one version or one kind of processor.
const INNER: [&str; 9] = ["bin", "binaries", "win64", "win32", "x64", "x86", "application", "current", "resources"];

/// The same path for every version of a program: "app-1.0.92" becomes "app-*".
pub fn without_version(path: &str) -> String {
    let mut plain = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        plain.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
        // The dot in "tool 1.2.exe" belongs to what follows.
        let number = rest[..end].trim_end_matches('.');
        plain.push_str(if number.contains('.') { "*" } else { number });
        rest = &rest[number.len()..];
    }
    plain + rest
}

pub fn file_name(path: &str) -> &str {
    path.rsplit_once('\\').map_or(path, |(_, name)| name)
}

pub fn is_steam_game(path: &str) -> bool {
    path.contains(STEAM)
}

/// "c:\program files\windowsapps\one.program_1.2.3", for a program from a store.
fn library_folder(path: &str) -> Option<&str> {
    let start = LIBRARIES.iter().find_map(|library| Some(path.find(library)? + library.len()))?;
    let length = path[start..].find('\\')?;
    Some(&path[..start + length])
}

/// What Windows calls a program from its own store: "some.music_abc1" for
/// "c:\program files\windowsapps\some.music_1.2.3_x64__abc1\music.exe".
pub fn package(path: &str) -> Option<String> {
    let folder = library_folder(path).filter(|folder| folder.contains(WINDOWS_STORE))?;
    let (name, rest) = file_name(folder).split_once('_')?;
    let (_, publisher) = rest.rsplit_once('_')?;
    Some(format!("{name}_{publisher}"))
}

/// The folder that belongs to this program alone, if it has one.
fn home(path: &str) -> Option<&str> {
    if let Some(folder) = library_folder(path) {
        return Some(folder);
    }
    let (mut folder, _) = path.rsplit_once('\\')?;
    loop {
        let (outer, name) = folder.rsplit_once('\\')?;
        if !INNER.contains(&name) && without_version(name) == name {
            return (!SHARED.contains(&name)).then_some(folder);
        }
        folder = outer;
    }
}

/// Whether one program file is a part of the same program as another.
pub fn is_part_of(path: &str, other: &str) -> bool {
    if path == other {
        return true;
    }
    // A game lies within the folder of the store, and is still a program of its own.
    if library_folder(path) != library_folder(other) {
        return false;
    }
    home(other).is_some_and(|home| path.strip_prefix(home).is_some_and(|rest| rest.starts_with('\\')))
}

/// What stays the same when a program is updated, to find it again. A program from Windows'
/// own store counts as one, whichever of its files runs.
pub fn key(path: &str) -> String {
    let package = library_folder(path).filter(|folder| folder.contains(WINDOWS_STORE));
    without_version(package.unwrap_or(path))
}

/// Every word on its own between single spaces, so that "eset" is not found in "reset".
pub fn words(text: &str) -> String {
    let words = text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
    words.fold(String::from(" "), |all, word| all + word + " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_does_not_change_the_key() {
        for (path, same) in [
            (r"c:\apps\sync\135.0.1.0\sync.exe", r"c:\apps\sync\*\sync.exe"),
            (r"c:\apps\chat\app-1.0.9012\chat.exe", r"c:\apps\chat\app-*\chat.exe"),
            (r"c:\apps\tool 1.2.exe", r"c:\apps\tool *.exe"),
            (r"c:\apps\7zip\x64\7z.exe", r"c:\apps\7zip\x64\7z.exe"),
            (
                r"c:\program files\windowsapps\some.music_1.314.0_x64__abc1\music.exe",
                r"c:\program files\windowsapps\some.music_*_x64__abc1",
            ),
            (r"d:\steamapps\common\game 2\bin\game.exe", r"d:\steamapps\common\game 2\bin\game.exe"),
        ] {
            assert_eq!(key(path), same);
        }
    }

    #[test]
    fn parts_live_in_the_programs_own_folder() {
        for (part, program, expected) in [
            (r"c:\riot\client\ui\ui.exe", r"c:\riot\client\service.exe", true),
            (r"c:\riot\game\game.exe", r"c:\riot\client\service.exe", false),
            (r"c:\apps\chat\update.exe", r"c:\apps\chat\app-1.0.9\chat.exe", true),
            (r"c:\apps\web\application\web.exe", r"c:\apps\web\application\web.exe", true),
            // Everything in a shared folder is on its own.
            (r"c:\users\me\downloads\one.exe", r"c:\users\me\downloads\two.exe", false),
            (r"c:\program files\one\one.exe", r"c:\program files\two.exe", false),
            (r"c:\one.exe", r"c:\two.exe", false),
            // A longer name is another folder.
            (r"c:\apps\chatty\chatty.exe", r"c:\apps\chat\chat.exe", false),
            // Games lie within the folder of the store.
            (r"c:\steam\steamapps\common\game\game.exe", r"c:\steam\steam.exe", false),
            (r"c:\steam\steamapps\common\game\bin\a.exe", r"c:\steam\steamapps\common\game\b.exe", true),
            (r"c:\steam\bin\web.exe", r"c:\steam\steam.exe", true),
        ] {
            assert_eq!(is_part_of(part, program), expected, "{part} in {program}");
        }
    }

    #[test]
    fn only_the_windows_store_has_packages() {
        let music = r"c:\program files\windowsapps\some.music_1.2.3_x64__abc1\bin\music.exe";
        assert_eq!(package(music).as_deref(), Some("some.music_abc1"));
        assert_eq!(package(r"c:\steam\steamapps\common\a_game_2\game.exe"), None);
        assert_eq!(package(r"c:\apps\chat\chat.exe"), None);
    }

    #[test]
    fn words_are_whole() {
        assert_eq!(words(r"C:\Apps\Big-Tool (x64)"), " C Apps Big Tool x64 ");
        assert_eq!(words(""), " ");
    }
}
