//! What Windows and its programs are called, and where they live.

use super::path::{file_name, words};
use super::rules::{has, Limits};

pub const SEPARATOR: char = '\\';

/// What starts programs because the user wants it. It runs from the time of signing in.
pub const DESKTOP: &[&str] = &["explorer.exe"];

/// Who it was, if a program started when the user signed in.
pub const SIGN_IN: &str = "Windows";

pub const STEAM_ITSELF: &[&str] = &["steam.exe"];

/// What starts programs for the user or for Windows, and has nothing to do with them after.
pub const LAUNCHERS: &[&str] = &[
    "explorer.exe",
    "sihost.exe",
    "svchost.exe",
    "services.exe",
    "userinit.exe",
    "winlogon.exe",
    "wininit.exe",
    "taskhostw.exe",
    "runtimebroker.exe",
];

/// A program with one of these runs commands. Nobody but the user knows whether they matter.
/// "conhost.exe" is not here, since it also comes with any helper that has no window.
pub const SHELLS: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "bash.exe",
    "zsh.exe",
    "fish.exe",
    "nu.exe",
    "wsl.exe",
    "openconsole.exe",
    "windowsterminal.exe",
];

/// They open pages and files with any program, which does not need them after that.
pub const OPENERS: &[&str] =
    &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe"];

const WINDOWS_STORE: &str = r"\windowsapps\";
const STEAM: &str = r"\steamapps\common\";
/// Folders where a store keeps its programs, one folder for each.
const LIBRARIES: [&str; 2] = [WINDOWS_STORE, STEAM];

/// Folders that many unrelated programs share.
pub const SHARED: &[&str] = &[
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
pub const INNER: &[&str] = &["bin", "binaries", "win64", "win32", "x64", "x86", "application", "current", "resources"];

/// Most of what Microsoft makes belongs to Windows. These are programs like any other, found
/// by their path, some with a name that says more than their own.
const OPTIONAL_MICROSOFT: &[(&str, &str)] = &[
    ("yourphone", "Phone Link"),
    ("crossdevice", "Mobile devices"),
    ("vctip", "Visual Studio feedback"),
    ("onedrive", ""),
    ("teams", ""),
    ("msteams", ""),
    ("edge", ""),
    ("office", ""),
    ("vs code", ""),
    ("visual studio", ""),
    ("skypeapp", "Skype"),
    ("gamingapp", "Xbox"),
    ("copilot", ""),
    ("outlookforwindows", "Outlook"),
    ("todos", "To Do"),
    ("clipchamp", ""),
];

pub fn is_steam_game(path: &str) -> bool {
    path.contains(STEAM)
}

/// "c:\program files\windowsapps\one.program_1.2.3", for a program from a store.
pub fn library_folder(path: &str) -> Option<&str> {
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

/// The folder that Windows makes for a user has others within, which are in the list above.
pub fn is_of_user(_folder: &str) -> bool {
    false
}

/// The folder of a program from Windows' own store.
pub fn store_folder(path: &str) -> Option<&str> {
    library_folder(path).filter(|folder| folder.contains(WINDOWS_STORE))
}

/// The path without the name of the user, who may be called like something in the lists.
pub fn own_path(path: &str) -> &str {
    let rest = path.split_once(r":\users\").map(|(_, rest)| rest);
    rest.and_then(|rest| rest.split_once('\\')).map_or(path, |(_, rest)| rest)
}

pub fn is_in_windows(path: &str) -> bool {
    path.get(1..).is_some_and(|rest| rest.starts_with(r":\windows\"))
}

fn optional_microsoft(path: &str) -> Option<&'static str> {
    let path = words(own_path(path));
    OPTIONAL_MICROSOFT.iter().find(|(word, _)| has(&path, word)).map(|(_, name)| *name)
}

/// A name for the few programs that have none, or one that says nothing.
pub fn better_name(path: &str) -> Option<&'static str> {
    optional_microsoft(path).filter(|name| !name.is_empty())
}

/// Nothing more than for any other system.
pub const LEFT_ALONE: &[&str] = &[];

/// What only Windows knows about a program, whose names are in `says`.
pub fn limits(path: &str, says: &str) -> Limits {
    let is_microsoft = has(says, "microsoft") || has(says, "microsoftwindows");
    if is_in_windows(path) || is_microsoft && optional_microsoft(path).is_none() {
        Limits::LeftAlone
    } else {
        Limits::None
    }
}
