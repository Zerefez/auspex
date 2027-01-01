//! Which program a process or a command stands for. The file alone does not say that: all
//! programs in Python run the same one, and those in a sandbox have files of the same names.

use super::path::{file_name, is_part_of, key};
use super::system::{FLATPAK, SNAP};
use crate::platform::desktop_file::DesktopFile;
use crate::platform::{paths, processes};
use std::path::{Path, PathBuf};

/// They run the programs of others. Their names can end with a version, such as "python3.12".
#[rustfmt::skip]
const INTERPRETERS: [&str; 20] = [
    "python", "perl", "ruby", "node", "nodejs", "electron", "java", "gjs", "gjs-console", "lua", "php", "mono", "deno",
    "bun", "sh", "bash", "dash", "zsh", "fish", "ksh",
];

/// A path that stands for the program of a process. `None` if it hides its file.
pub fn of_process(number: u32) -> Option<String> {
    let group = processes::group(number).unwrap_or_default();
    let file = processes::file(number)?;
    if let Some(name) = flatpak_in(&group) {
        return Some(format!("{FLATPAK}{name}{file}"));
    }
    if file.contains("/.mount_") {
        // Each start of an AppImage has another folder.
        if let Some(image) = processes::variable(number, "APPIMAGE") {
            return Some(image);
        }
    }
    let arguments = processes::arguments(number);
    Some(program(&file, &arguments, processes::folder(number).as_deref()))
}

/// The same for a command from the menu, or from what starts at sign-in.
pub fn of_command(command: &[String]) -> Option<String> {
    let is_setting = |word: &&String| word.contains('=') && !word.starts_with('/');
    let words: Vec<&String> = match command.first()?.as_str() {
        "env" | "/usr/bin/env" => command[1..].iter().skip_while(is_setting).collect(),
        _ => command.iter().collect(),
    };
    let first = words.first()?;
    if file_name(first) == "flatpak" {
        let name = words[1..].iter().find(|word| !word.starts_with('-') && word.contains('.'))?;
        return Some(format!("{FLATPAK}{name}"));
    }
    if let Some(name) = first.strip_prefix("/snap/bin/") {
        // "/snap/bin/office.writer" is one of several commands of "office".
        return Some(format!("{SNAP}{}", name.split('.').next().unwrap_or(name)));
    }
    let file = if first.starts_with('/') { PathBuf::from(first) } else { found(first)? };
    let file = file.canonicalize().ok()?.into_os_string().into_string().ok()?;
    let arguments: Vec<String> = words.into_iter().cloned().collect();
    Some(program(&file, &arguments, None))
}

fn found(name: &str) -> Option<PathBuf> {
    paths::programs().into_iter().map(|folder| folder.join(name)).find(|file| file.is_file())
}

/// "app-flatpak-org.music-1234.scope" is how Flatpak names a group.
fn flatpak_in(group: &str) -> Option<&str> {
    let (name, _) = group.split("/app-flatpak-").nth(1)?.split('/').next()?.rsplit_once('-')?;
    Some(name)
}

/// The script, if the file only runs one.
fn program(file: &str, arguments: &[String], folder: Option<&Path>) -> String {
    let name = file_name(file).trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    if name.starts_with("wine") {
        // It takes the place of the name: "C:\game\game.exe".
        let program = arguments.first().filter(|name| name.contains('\\'));
        return program.map_or_else(|| file.into(), |name| format!("/wine/{}", name.replace('\\', "/")));
    }
    if !INTERPRETERS.contains(&name) {
        return file.into();
    }
    match script(name, arguments.get(1..).unwrap_or_default()) {
        Some(Script::File(script)) => {
            let path = folder.unwrap_or(Path::new("/")).join(script);
            let path = path.canonicalize().unwrap_or(path);
            path.into_os_string().into_string().unwrap_or_else(|_| file.into())
        }
        Some(Script::Part(name)) => format!("{file}:{name}"),
        None => file.into(),
    }
}

#[derive(Debug, PartialEq)]
enum Script<'a> {
    File(&'a str),
    /// A part that the interpreter finds by itself.
    Part(&'a str),
}

fn script<'a>(interpreter: &str, arguments: &'a [String]) -> Option<Script<'a>> {
    let is_java = interpreter == "java";
    let mut words = arguments.iter().map(String::as_str);
    while let Some(word) = words.next() {
        match word {
            "-jar" if is_java => return words.next().map(Script::File),
            "-m" if interpreter == "python" => return words.next().map(Script::Part),
            "-c" | "-e" | "--eval" => return None,
            // These have a value behind them.
            "-cp" | "-classpath" | "--class-path" | "--module-path" | "--add-modules" if is_java => drop(words.next()),
            "-W" | "-X" if interpreter == "python" => drop(words.next()),
            _ if word.starts_with('-') => {}
            _ if is_java => return Some(Script::Part(word)),
            _ => return Some(Script::File(word)),
        }
    }
    None
}

/// Whether an entry in the menu, or one that starts at sign-in, starts the program at `path`.
/// `start` is what `of_command` says about it.
pub fn starts(start: &str, path: &str) -> bool {
    let is_shared =
        |path: &str| ["/usr/bin/", "/usr/local/bin/", "/usr/games/", "/bin/"].iter().any(|it| path.starts_with(it));
    key(start) == key(path)
        || is_part_of(path, start)
        || is_part_of(start, path)
        // "/usr/bin/firefox" is a script that starts "/usr/lib/firefox/firefox".
        || is_shared(start) && file_name(start) == file_name(path)
}

/// An entry of the menu with what it starts.
pub struct Known {
    pub file: DesktopFile,
    pub start: String,
}

impl Known {
    pub fn new(file: DesktopFile) -> Option<Self> {
        let start = of_snap(&file.path).or_else(|| of_command(&file.command))?;
        Some(Known { file, start })
    }
}

/// Snap puts its name before that of the file, "office_writer.desktop". The command of a helper
/// may be a false one, which only keeps it out of the menu.
fn of_snap(file: &Path) -> Option<String> {
    let name = file.strip_prefix("/var/lib/snapd/desktop/applications").ok()?.to_str()?;
    Some(format!("{SNAP}{}", name.split_once('_')?.0))
}

/// The entry that describes the program at `path` best: some have more than one, such as for a
/// new window, and a private one.
pub fn describe<'a>(menu: &'a [Known], path: &str) -> Option<&'a Known> {
    let of_it = || menu.iter().filter(|known| known.file.is_in_menu && starts(&known.start, path));
    let is_exact = |known: &&Known| key(&known.start) == key(path);
    let shortest = |known: &&Known| known.file.command.len();
    of_it().filter(is_exact).min_by_key(shortest).or_else(|| of_it().min_by_key(shortest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split(' ').map(String::from).collect()
    }

    #[test]
    fn a_script_is_the_program_and_not_what_runs_it() {
        for (file, arguments, expected) in [
            ("/usr/bin/feh", "feh a.png", "/usr/bin/feh"),
            ("/usr/bin/python3.12", "python3 -u /opt/one/main.py --x", "/opt/one/main.py"),
            ("/usr/bin/python3.12", "python3 main.py", "/work/main.py"),
            ("/usr/bin/python3.12", "python3 -m http.server 80", "/usr/bin/python3.12:http.server"),
            ("/usr/bin/python3.12", "python3 -c pass", "/usr/bin/python3.12"),
            ("/usr/lib/jvm/17/bin/java", "java -Xmx1g -cp a.jar:b.jar org.Game x", "/usr/lib/jvm/17/bin/java:org.Game"),
            ("/usr/lib/jvm/17/bin/java", "java -jar /opt/tool/tool.jar", "/opt/tool/tool.jar"),
            ("/usr/lib/electron28/electron", "electron --flag /usr/lib/notes/app.asar", "/usr/lib/notes/app.asar"),
            ("/usr/bin/bash", "bash", "/usr/bin/bash"),
            ("/usr/bin/bash", "sh -c x", "/usr/bin/bash"),
            ("/usr/lib/wine/wine64-preloader", r"C:\Games\One\one.exe -x", "/wine/C:/Games/One/one.exe"),
        ] {
            assert_eq!(program(file, &words(arguments), Some(Path::new("/work"))), expected, "{arguments}");
        }
    }

    #[test]
    fn the_file_of_a_snap_says_whose_it_is() {
        let of = |file| of_snap(Path::new(file));
        let file = "/var/lib/snapd/desktop/applications/office_writer.desktop";
        assert_eq!(of(file).as_deref(), Some("/snap/office"));
        assert_eq!(of("/usr/share/applications/my_office.desktop"), None);
    }

    #[test]
    fn sandboxes_say_which_program_is_in_them() {
        let group = "/user.slice/user@1000.service/app.slice/app-flatpak-org.my-music.App-1234.scope";
        assert_eq!(flatpak_in(group), Some("org.my-music.App"));
        assert_eq!(flatpak_in("/user.slice/app.slice/app-gnome-firefox-12.scope"), None);
        let run = "/usr/bin/flatpak run --branch=stable --command=music org.my-music.App --x";
        assert_eq!(of_command(&words(run)).as_deref(), Some("/flatpak/org.my-music.App"));
        assert_eq!(of_command(&words("env HINT=/a.desktop /snap/bin/office.writer")).as_deref(), Some("/snap/office"));
    }

    #[test]
    fn an_entry_finds_its_program() {
        for (start, path, is_it) in [
            ("/usr/bin/firefox", "/usr/lib/firefox/firefox", true),
            ("/opt/google/chrome/google-chrome", "/opt/google/chrome/chrome", true),
            ("/usr/share/code/bin/code", "/usr/share/code/code", true),
            ("/flatpak/org.music", "/flatpak/org.music/app/bin/music", true),
            ("/snap/firefox", "/snap/firefox/48/usr/lib/firefox/firefox", true),
            ("/usr/bin/vim", "/usr/bin/feh", false),
            ("/home/me/apps/feh", "/usr/bin/feh", false),
        ] {
            assert_eq!(starts(start, path), is_it, "{start} and {path}");
        }
    }
}
