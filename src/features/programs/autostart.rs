//! What starts programs when the user signs in, and how to switch that off. It works the way
//! Task Manager does it, so everything shows there too, and can be switched on again there.

use super::path::{file_name, is_part_of, without_version};
use super::system::package;
use crate::platform::registry::{Key, Root};
use crate::platform::{file_info, link, paths, tasks};
use std::io::Result;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Where Windows looks for what to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    UserRun,
    PcRun,
    /// For programs with 32 bits.
    PcRun32,
    UserFolder,
    PcFolder,
    /// Programs from Windows' own store ask for it themselves.
    Store,
    /// In Task Scheduler.
    Task,
}

const RUN: [(Place, Root, &str); 3] = [
    (Place::UserRun, Root::User, r"Software\Microsoft\Windows\CurrentVersion\Run"),
    (Place::PcRun, Root::Pc, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run"),
    (Place::PcRun32, Root::Pc, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"),
];

const STORE: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";
/// The value that a program from the store has there, and what it means.
const STATE: &str = "State";
const OFF_BY_USER: u32 = 1;
const ON: u32 = 2;

impl Place {
    pub const ALL: [Place; 7] =
        [Place::UserRun, Place::PcRun, Place::PcRun32, Place::UserFolder, Place::PcFolder, Place::Store, Place::Task];

    /// For the file with the user's choices.
    pub fn name(self) -> &'static str {
        match self {
            Place::UserRun => "user-run",
            Place::PcRun => "pc-run",
            Place::PcRun32 => "pc-run-32",
            Place::UserFolder => "user-folder",
            Place::PcFolder => "pc-folder",
            Place::Store => "store",
            Place::Task => "task",
        }
    }

    /// The key in which Windows notes which of its entries are off.
    fn notes(self) -> Option<(Root, String)> {
        let (root, name) = match self {
            Place::UserRun => (Root::User, "Run"),
            Place::PcRun => (Root::Pc, "Run"),
            Place::PcRun32 => (Root::Pc, "Run32"),
            Place::UserFolder => (Root::User, "StartupFolder"),
            Place::PcFolder => (Root::Pc, "StartupFolder"),
            Place::Store | Place::Task => return None,
        };
        Some((root, format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\{name}")))
    }
}

/// Something that starts with Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub place: Place,
    pub name: String,
    /// What Windows had noted about it, to put that back. Often nothing.
    pub note: Vec<u8>,
}

/// What an entry starts, in lower case.
#[derive(Debug, PartialEq)]
struct Start {
    program: String,
    /// With the arguments.
    command: String,
}

/// What is known of a program, to find the entries that start it once it has ended.
#[derive(Clone, Debug, Default)]
pub struct Traces {
    /// The paths of the files that it ran, in lower case.
    pub own: Vec<String>,
    pub makers: Vec<String>,
    /// The paths of everything else that ran.
    pub others: Vec<String>,
}

/// Every entry that starts this program and is switched on.
pub fn find(program: &Traces) -> Vec<Entry> {
    let mut found = Vec::new();
    let maker = |path: &str| file_info::read(path).maker;
    let mut add = |place, name: String, start: &Start| {
        if start.is_of(program, maker) {
            let note = note(place, &name);
            if is_on(&note) {
                found.push(Entry { place, name, note });
            }
        }
    };
    for (place, root, key) in RUN {
        let Some(key) = Key::open(root, key) else { continue };
        for name in key.values() {
            if let Some(command) = key.text(&name) {
                add(place, name, &Start::from_command(&command));
            }
        }
    }
    for (place, folder) in [(Place::UserFolder, paths::startup()), (Place::PcFolder, paths::common_startup())] {
        for file in folder.iter().flat_map(std::fs::read_dir).flatten().flatten() {
            if let Some(start) = Start::from_file(&file.path()) {
                add(place, file.file_name().to_string_lossy().into(), &start);
            }
        }
    }
    for (name, plan) in tasks::plans() {
        if let Some(start) = Start::from_plan(&plan) {
            add(Place::Task, name, &start);
        }
    }
    found.extend(program.own.iter().find_map(|path| package(path)).iter().flat_map(|package| of_package(package)));
    // Neither a tab nor a line end could be read back from the file with the user's choices.
    found.retain(|entry| !entry.name.contains(char::is_control));
    found
}

fn note(place: Place, name: &str) -> Vec<u8> {
    let key = place.notes().and_then(|(root, path)| Key::open(root, &path));
    key.and_then(|key| key.bytes(name)).unwrap_or_default()
}

fn is_on(note: &[u8]) -> bool {
    note.first().is_none_or(|first| first % 2 == 0)
}

fn of_package(package: &str) -> Vec<Entry> {
    let state = |task: &str| Key::open(Root::User, &format!(r"{STORE}\{package}\{task}"))?.number(STATE);
    let tasks = Key::open(Root::User, &format!(r"{STORE}\{package}")).map(|key| key.keys()).unwrap_or_default();
    let on = tasks.into_iter().filter(|task| state(task) == Some(ON));
    on.map(|task| Entry { place: Place::Store, name: format!(r"{package}\{task}"), note: Vec::new() }).collect()
}

impl Entry {
    pub fn is_same(&self, other: &Entry) -> bool {
        self.place == other.place && self.name.eq_ignore_ascii_case(&other.name)
    }

    pub fn switch_off(&self) -> Result<()> {
        match self.place.notes() {
            Some((root, path)) => write_off(&Key::open_to_change(root, &path)?, self),
            None if self.place == Place::Task => tasks::run(&["/Change", "/TN", &self.name, "/DISABLE"]),
            None => self.set_state(OFF_BY_USER),
        }
    }

    /// The way it was before.
    pub fn switch_on(&self) -> Result<()> {
        match self.place.notes() {
            Some((root, path)) => write_back(&Key::open_to_change(root, &path)?, self),
            None if self.place == Place::Task => tasks::run(&["/Change", "/TN", &self.name, "/ENABLE"]),
            None => self.set_state(ON),
        }
    }

    fn set_state(&self, state: u32) -> Result<()> {
        Key::open_to_change(Root::User, &format!(r"{STORE}\{}", self.name))?.set_number(STATE, state)
    }
}

/// An odd number, and since when. The note is always twelve bytes long.
fn write_off(notes: &Key, entry: &Entry) -> Result<()> {
    const USUAL: u8 = 2;
    let kind = u32::from(entry.note.first().copied().unwrap_or(USUAL) | 1);
    let note: Vec<u8> = kind.to_le_bytes().into_iter().chain(now().to_le_bytes()).collect();
    notes.set_bytes(&entry.name, &note)
}

fn write_back(notes: &Key, entry: &Entry) -> Result<()> {
    if entry.note.is_empty() {
        // It is fine if someone else was faster.
        let _ = notes.remove(&entry.name);
        return Ok(());
    }
    notes.set_bytes(&entry.name, &entry.note)
}

/// Windows counts time in steps of 100 ns since the year 1601.
fn now() -> u64 {
    const SECONDS_FROM_1601_TO_1970: u64 = 11_644_473_600;
    let since_1970 = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    (since_1970.as_nanos() / 100) as u64 + SECONDS_FROM_1601_TO_1970 * 10_000_000
}

impl Start {
    fn new(program: &str, arguments: &str) -> Self {
        let program = program.to_lowercase();
        Start { command: format!("{program} {}", arguments.to_lowercase()), program }
    }

    /// "C:\Apps\Big Tool\tool.exe -quiet", with or without quotes around the path.
    fn from_command(command: &str) -> Self {
        let command = command.trim();
        if let Some((program, arguments)) = command.strip_prefix('"').and_then(|rest| rest.split_once('"')) {
            return Self::new(program, arguments);
        }
        const END: &str = ".exe";
        let small = command.to_ascii_lowercase();
        let mut ends = small.match_indices(END).map(|(at, _)| at + END.len());
        let is_whole = |end: &usize| small[*end..].chars().next().is_none_or(char::is_whitespace);
        let end = ends.find(is_whole).or_else(|| small.find(char::is_whitespace)).unwrap_or(small.len());
        Self::new(&command[..end], &command[end..])
    }

    /// Something in a Startup folder: a shortcut, or the program itself.
    fn from_file(file: &Path) -> Option<Self> {
        if file.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("lnk")) {
            let (program, arguments) = link::target(file)?;
            return Some(Self::new(&program, &arguments));
        }
        Some(Self::new(file.to_str()?, ""))
    }

    /// `None` if the task is off, or also runs at other times: mostly that is an updater.
    fn from_plan(plan: &str) -> Option<Self> {
        const OFF: &str = "<Enabled>false</Enabled>";
        let triggers = inside(plan, "Triggers")?;
        let names = triggers.split('<').filter_map(|tag| tag.split([' ', '/', '>']).next());
        let mut kinds = names.filter(|name| name.ends_with("Trigger")).peekable();
        let is_only_at_sign_in = kinds.peek().is_some() && kinds.all(|kind| kind == "LogonTrigger");
        let is_off = triggers.contains(OFF) || inside(plan, "Settings").is_some_and(|s| s.contains(OFF));
        if !is_only_at_sign_in || is_off {
            return None;
        }
        let program = with_variables(&plain(inside(plan, "Command")?), &|name| std::env::var(name).ok());
        let arguments = plain(inside(plan, "Arguments").unwrap_or_default());
        Some(Self::new(program.trim().trim_matches('"'), &arguments))
    }

    fn is_of(&self, program: &Traces, maker: impl Fn(&str) -> String) -> bool {
        // An update may have put the program into another folder since.
        let command = without_version(&self.command);
        if program.own.iter().any(|path| command.contains(&without_version(path))) {
            return true;
        }
        let is_part = program.own.iter().any(|path| is_part_of(&self.program, path));
        if !is_part || program.others.contains(&self.program) {
            return false;
        }
        // Some let a helper start them, which gets their name or comes from the same maker.
        let is_named = program.own.iter().any(|path| self.command.contains(file_name(path)));
        is_named || Some(maker(&self.program)).filter(|m| !m.is_empty()).is_some_and(|m| program.makers.contains(&m))
    }
}

/// The text between the first "<name>" and its end. Enough for the few simple parts of a plan.
fn inside<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let length = xml[start..].find(&format!("</{name}>"))?;
    Some(&xml[start..start + length])
}

/// XML writes some letters in another way.
fn plain(xml: &str) -> String {
    let text = xml.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'");
    text.replace("&amp;", "&")
}

/// Fills in the likes of "%windir%". What has no value stays.
fn with_variables(text: &str, value: &dyn Fn(&str) -> Option<String>) -> String {
    let Some((before, rest)) = text.split_once('%') else { return text.into() };
    match rest.split_once('%').and_then(|(name, after)| Some((value(name)?, after))) {
        Some((filled, after)) => format!("{before}{filled}{}", with_variables(after, value)),
        None => format!("{before}%{}", with_variables(rest, value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::registry::TestKey;

    fn start(program: &str, arguments: &str) -> Start {
        Start::new(program, arguments)
    }

    #[test]
    fn a_command_can_be_written_in_many_ways() {
        for (command, program, arguments) in [
            (r#""C:\Apps\Big Tool\Tool.exe" -Quiet"#, r"C:\Apps\Big Tool\Tool.exe", " -quiet"),
            (r"C:\Apps\Big Tool\tool.exe -quiet", r"C:\Apps\Big Tool\tool.exe", " -quiet"),
            (r"C:\Apps\tool.exe.d\real.exe", r"C:\Apps\tool.exe.d\real.exe", ""),
            (r"C:\Größe\Ünit.exe", r"c:\größe\ünit.exe", ""),
            ("wscript C:\\run.vbs", "wscript", " c:\\run.vbs"),
            ("", "", ""),
        ] {
            assert_eq!(Start::from_command(command), start(program, arguments), "{command}");
        }
    }

    #[test]
    fn an_entry_belongs_to_the_program_that_it_starts() {
        let chat = Traces {
            own: vec![r"c:\apps\chat\app-1.0.9\chat.exe".into()],
            makers: vec!["Chat Inc.".into()],
            others: vec![r"c:\apps\chat\notes.exe".into()],
        };
        let maker = |path: &str| if path.contains("chat") { "Chat Inc.".into() } else { String::new() };
        for (program, arguments, expected) in [
            (r"c:\apps\chat\app-1.0.9\chat.exe", "", true),
            // The version from before an update.
            (r"c:\apps\chat\app-1.0.7\chat.exe", "--quiet", true),
            (r"c:\apps\chat\update.exe", "--processstart chat.exe", true),
            (r"c:\windows\system32\cmd.exe", r#"/c start "" "c:\apps\chat\app-1.0.9\chat.exe""#, true),
            // By the same maker, in the same folder.
            (r"c:\apps\chat\launcher.exe", "", true),
            // The same, but it runs as a program of its own.
            (r"c:\apps\chat\notes.exe", "", false),
            (r"c:\apps\chatty\chatty.exe", "", false),
            (r"c:\windows\explorer.exe", "", false),
            ("", "", false),
        ] {
            assert_eq!(start(program, arguments).is_of(&chat, maker), expected, "{program} {arguments}");
        }
        // Many tools share a folder and have nothing to do with each other.
        let tool = Traces { own: vec![r"c:\tools\one.exe".into()], ..Default::default() };
        assert!(!start(r"c:\tools\two.exe", "").is_of(&tool, |_| String::new()));
        assert!(start(r"c:\tools\one.exe", "").is_of(&tool, |_| String::new()));
    }

    #[test]
    fn only_tasks_that_run_at_sign_in_count() {
        let plan = |triggers: &str, settings: &str| {
            format!(
                "<Task><Triggers>{triggers}</Triggers><Settings>{settings}</Settings><Actions Context=\"Author\">\
                 <Exec><Command>\"C:\\A &amp; B\\tool.exe\"</Command><Arguments>-Quiet</Arguments></Exec></Actions></Task>"
            )
        };
        let sign_in = "<LogonTrigger><Enabled>true</Enabled></LogonTrigger>";
        let expected = Some(start(r"c:\a & b\tool.exe", "-quiet"));
        assert_eq!(Start::from_plan(&plan(sign_in, "<Enabled>true</Enabled>")), expected);
        assert_eq!(Start::from_plan(&plan("<LogonTrigger id=\"x\" />", "")), expected);
        assert_eq!(Start::from_plan(&plan(sign_in, "<Enabled>false</Enabled>")), None);
        assert_eq!(Start::from_plan(&plan("<LogonTrigger><Enabled>false</Enabled></LogonTrigger>", "")), None);
        assert_eq!(Start::from_plan(&plan("", "")), None);
        for other in ["TimeTrigger", "CalendarTrigger", "WnfStateChangeTrigger"] {
            let other = format!("<{other}></{other}>");
            assert_eq!(Start::from_plan(&plan(&other, "")), None);
            let updater = format!("{sign_in}{other}");
            assert_eq!(Start::from_plan(&plan(&updater, "")), None);
        }
        assert_eq!(Start::from_plan("nonsense"), None);
    }

    #[test]
    fn variables_get_their_value() {
        let value = |name: &str| (name == "windir").then(|| r"C:\Windows".into());
        for (text, expected) in [
            (r"%windir%\tool.exe", r"C:\Windows\tool.exe"),
            (r"%other%\%windir%", r"%other%\C:\Windows"),
            ("100%", "100%"),
            ("plain", "plain"),
        ] {
            assert_eq!(with_variables(text, &value), expected);
        }
    }

    #[test]
    fn what_is_switched_off_can_be_put_back() {
        let test = TestKey::new("notes");
        let notes = &test.key;
        let entry = |name: &str, note: &[u8]| Entry { place: Place::UserRun, name: name.into(), note: note.into() };
        let on = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        for (entry, off, after) in [
            (entry("Usual", &on), 3, Some(on.to_vec())),
            (
                entry("Other kind", &[6, 0, 0, 0, 9, 9, 9, 9, 9, 9, 9, 9]),
                7,
                Some(vec![6, 0, 0, 0, 9, 9, 9, 9, 9, 9, 9, 9]),
            ),
            (entry("Without a note", &[]), 3, None),
        ] {
            assert!(is_on(&entry.note));
            write_off(notes, &entry).unwrap();
            let note = notes.bytes(&entry.name).unwrap();
            assert_eq!((note.len(), note[0], is_on(&note)), (12, off, false));
            write_back(notes, &entry).unwrap();
            assert_eq!(notes.bytes(&entry.name), after);
            // Nothing is left to do the second time, which is fine.
            write_back(notes, &entry).unwrap();
        }
    }

    #[test]
    fn time_is_counted_like_windows_does() {
        const YEAR: u64 = 365 * 24 * 3600 * 10_000_000;
        assert!((now() / YEAR) + 1601 >= 2025);
    }
}
