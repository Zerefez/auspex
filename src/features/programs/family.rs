//! Which processes make up one program.

use super::autostart::Traces;
use super::name::name;
use super::path::{file_name, is_part_of, is_steam_game, key};
use super::rules::{self, Limits};
use super::{Part, Use};
use std::collections::HashMap;

/// What starts programs for the user or for Windows, and has nothing to do with them after.
const LAUNCHERS: [&str; 9] = [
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
const SHELLS: [&str; 10] = [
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

/// They open pages for any program, which does not need them after that.
const BROWSERS: [&str; 7] =
    ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe"];

/// From this on, a program in the background does real work: a part of one processor core, and
/// bytes a second.
const BUSY_CORE: f64 = 0.05;
const BUSY_TRAFFIC: f64 = 1e6;

/// A program: everything that was started from the same file, and the parts that it started.
#[derive(Debug)]
pub struct Family<'a> {
    pub key: String,
    /// The processes that started all the others. Mostly there is only one.
    pub roots: Vec<&'a Part>,
    /// All its processes, the oldest first.
    pub parts: Vec<&'a Part>,
    /// Programs of their own that this one started, such as a game from its store.
    pub started: Vec<&'a Part>,
    pub starter: Starter<'a>,
}

/// Who started a program.
#[derive(Clone, Copy, Debug)]
pub enum Starter<'a> {
    /// From the taskbar, the start menu or a folder.
    User,
    /// Windows, when the user signed in.
    SignIn,
    Program(&'a Part),
    Unknown,
}

/// Follows processes back to the one that started them all.
struct Origins<'a> {
    parts: HashMap<u32, &'a Part>,
    known: &'a [&'a str],
}

impl<'a> Origins<'a> {
    /// `None` if it has ended. Its number may belong to a newer process by now.
    fn parent(&self, part: &Part) -> Option<&'a Part> {
        let parent = self.parts.get(&part.parent).copied()?;
        (parent.id != part.id && parent.id.started <= part.id.started).then_some(parent)
    }

    /// The first process of the program that `part` belongs to.
    fn root(&self, part: &'a Part) -> &'a Part {
        // A chain is never this long, but Windows does not promise that it ends.
        const LONGEST: usize = 64;
        let mut root = part;
        for _ in 0..LONGEST {
            match self.parent(root) {
                Some(parent) if !is_launcher(parent) && !self.is_own_program(root, parent) => root = parent,
                _ => break,
            }
        }
        root
    }

    /// Something with its own button on the taskbar is a program of its own, unless it comes
    /// from the folder of the one that started it.
    fn is_own_program(&self, part: &Part, parent: &Part) -> bool {
        let (Some(path), Some(parent)) = (&part.path, &parent.path) else { return false };
        let is_known = || !self.known.is_empty() && self.known.contains(&key(path).as_str());
        (part.on_taskbar || is_known()) && !is_part_of(path, parent)
    }

    fn starter(&self, root: &Part) -> Starter<'a> {
        /// Windows takes its time with what starts at sign-in. In steps of 100 ns.
        const SIGN_IN: u64 = 3 * 60 * 10_000_000;
        match self.parent(root) {
            Some(shell) if shell.is_named(&["explorer.exe"]) => {
                let is_early = root.id.started - shell.id.started < SIGN_IN;
                if is_early {
                    Starter::SignIn
                } else {
                    Starter::User
                }
            }
            Some(parent) if !is_launcher(parent) => Starter::Program(parent),
            _ => Starter::Unknown,
        }
    }
}

fn is_launcher(part: &Part) -> bool {
    part.is_service || part.is_named(&LAUNCHERS)
}

/// All programs of the user, without the services of Windows. Those with the keys in `known`
/// are always on their own, whoever started them.
pub fn families<'a>(all: &'a [Part], known: &'a [&'a str]) -> Vec<Family<'a>> {
    let origins = Origins { parts: all.iter().map(|part| (part.id.number, part)).collect(), known };
    let mut families: Vec<Family> = Vec::new();
    let mut places = HashMap::new();
    let mut in_order: Vec<_> = all.iter().filter(|part| !part.is_service).collect();
    in_order.sort_by_key(|part| part.id.started);
    for part in in_order {
        let root = origins.root(part);
        // Without a path it is still a program, only one that nobody may touch.
        let key = root.path.as_deref().map_or_else(|| root.id.number.to_string(), key);
        let place = *places.entry(key.clone()).or_insert_with(|| {
            let starter = origins.starter(root);
            families.push(Family { key, roots: Vec::new(), parts: Vec::new(), started: Vec::new(), starter });
            families.len() - 1
        });
        families[place].parts.push(part);
        if root.id == part.id {
            families[place].roots.push(part);
        }
    }
    add_started(&mut families, all, &origins);
    families
}

/// Notes which programs need another one, because it started them.
fn add_started<'a>(families: &mut [Family<'a>], all: &'a [Part], origins: &Origins<'a>) {
    let parts = families.iter().enumerate().flat_map(|(i, family)| family.parts.iter().map(move |part| (part.id, i)));
    let family_of: HashMap<_, _> = parts.collect();
    let steam = families.iter().position(|family| family.parts.iter().any(|part| part.is_named(&["steam.exe"])));
    for part in all.iter().filter(|part| part.on_taskbar && !part.is_named(&BROWSERS)) {
        let parent = origins.parent(part).filter(|parent| !is_launcher(parent));
        let by_parent = parent.and_then(|parent| family_of.get(&parent.id).copied());
        // A game often starts through a small program that ends right away.
        let by_steam = steam.filter(|_| part.path.as_deref().is_some_and(is_steam_game));
        let own = family_of.get(&part.id).copied();
        if let Some(starter) = by_parent.or(by_steam).filter(|starter| Some(*starter) != own) {
            families[starter].started.push(part);
        }
    }
}

impl Family<'_> {
    /// The strictest of its parts counts for all.
    pub fn limits(&self, synced: &[String]) -> Limits {
        if self.parts.iter().any(|part| rules::is_untouchable(part)) {
            return Limits::LeftAlone;
        }
        self.roots.iter().map(|root| rules::limits(root, synced)).min().unwrap_or(Limits::LeftAlone)
    }

    /// That of its largest part, since a small one may only start it. Helpers from elsewhere
    /// have names of their own.
    pub fn name(&self) -> String {
        let own = self.parts.iter().filter(|part| part.path.as_deref().map(key).as_ref() == Some(&self.key));
        own.max_by_key(|part| part.memory).map_or_else(|| "Unnamed".into(), |part| name(part))
    }

    /// Without the helpers from elsewhere.
    fn own_parts(&self) -> impl Iterator<Item = (&Part, &str)> {
        let is_own = |path: &str| self.roots.iter().flat_map(|root| &root.path).any(|root| is_part_of(path, root));
        let with_path = self.parts.iter().filter_map(|part| Some((*part, part.path.as_deref()?)));
        with_path.filter(move |(_, path)| is_own(path))
    }

    /// The names of the files that are its own.
    pub fn files(&self) -> Vec<String> {
        let mut files: Vec<String> = self.own_parts().map(|(_, path)| file_name(path).into()).collect();
        files.sort();
        files.dedup();
        files
    }

    /// What to look for once it has ended. `all` is the scan that it comes from.
    pub fn traces(&self, all: &[Part]) -> Traces {
        let is_other = |part: &&Part| self.parts.iter().all(|own| own.id != part.id);
        Traces {
            own: self.own_parts().map(|(_, path)| path.into()).collect(),
            makers: self.own_parts().map(|(part, _)| part.maker.clone()).collect(),
            others: all.iter().filter(is_other).filter_map(|part| part.path.clone()).collect(),
        }
    }

    pub fn memory(&self) -> u64 {
        self.parts.iter().map(|part| part.memory).sum()
    }

    /// In processor cores: 0.5 is half of one.
    pub fn cores(&self) -> f64 {
        self.parts.iter().map(|part| part.cores).sum()
    }

    /// What it does for the user now, the most obvious first.
    pub fn used_for(&self) -> Use {
        let any = |has: fn(&Part) -> bool| self.parts.iter().any(|part| has(part));
        let traffic: f64 = self.parts.iter().map(|part| part.traffic).sum();
        if any(|part| part.on_screen) {
            Use::OnScreen
        } else if any(|part| part.has_sound) {
            Use::Sound
        } else if any(|part| part.is_named(&SHELLS)) {
            Use::Commands
        } else if any(|part| part.owns_clipboard) {
            Use::Clipboard
        } else if !self.started.is_empty() {
            Use::StartedOther
        } else if self.cores() >= BUSY_CORE || traffic >= BUSY_TRAFFIC {
            Use::Busy
        } else {
            Use::Nothing
        }
    }
}

impl Part {
    fn is_named(&self, names: &[&str]) -> bool {
        self.path.as_deref().is_some_and(|path| names.contains(&file_name(path)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::processes::Identity;

    const SHELL: &str = r"c:\windows\explorer.exe";

    /// Processes start in the order of their numbers.
    fn part(number: u32, parent: u32, path: &str) -> Part {
        let id = Identity { number, started: number.into() };
        Part { id, parent, path: Some(path.into()), memory: 10, ..Default::default() }
    }

    fn numbers(family: &Family) -> Vec<u32> {
        family.parts.iter().map(|part| part.id.number).collect()
    }

    fn find<'a>(families: &'a [Family<'a>], file: &str) -> &'a Family<'a> {
        families.iter().find(|family| family.key.ends_with(file)).unwrap_or_else(|| panic!("{file} is missing"))
    }

    #[test]
    fn helpers_belong_to_the_program_that_started_them() {
        let all = [
            part(1, 0, SHELL),
            part(2, 1, r"c:\apps\chat\chat.exe"),
            part(3, 2, r"c:\apps\chat\chat.exe"),
            part(4, 3, r"c:\program files (x86)\web view\view.exe"),
            part(5, 1, r"c:\apps\music\music.exe"),
        ];
        let families = families(&all, &[]);
        assert_eq!(numbers(find(&families, "chat.exe")), [2, 3, 4]);
        assert_eq!(numbers(find(&families, "music.exe")), [5]);
        assert_eq!(find(&families, "chat.exe").memory(), 30);
    }

    #[test]
    fn two_copies_are_one_program() {
        let all = [
            part(1, 0, SHELL),
            part(2, 1, r"c:\apps\chat\app-1.0.1\chat.exe"),
            part(3, 1, r"c:\apps\chat\app-1.0.2\chat.exe"),
        ];
        let families = families(&all, &[]);
        let chat = find(&families, "chat.exe");
        assert_eq!((numbers(chat), chat.roots.len()), (vec![2, 3], 2));
    }

    #[test]
    fn a_program_with_a_window_is_not_part_of_who_opened_it() {
        let browser = Part { on_taskbar: true, on_screen: true, ..part(3, 2, r"c:\apps\web\chrome.exe") };
        let all = [part(1, 0, SHELL), part(2, 1, r"c:\apps\chat\chat.exe"), browser];
        let families = families(&all, &[]);
        assert_eq!(numbers(find(&families, "chat.exe")), [2]);
        // Nor does a browser need the program that opened a page in it.
        assert_eq!(find(&families, "chat.exe").used_for(), Use::Nothing);
    }

    #[test]
    fn a_program_that_the_user_picked_is_always_on_its_own() {
        let all = [
            part(1, 0, SHELL),
            part(2, 1, r"c:\apps\store\store.exe"),
            part(3, 2, r"c:\apps\chat\chat.exe"),
            part(4, 3, r"c:\apps\chat\helper.exe"),
        ];
        assert_eq!(numbers(find(&families(&all, &[]), "store.exe")), [2, 3, 4]);
        let known = [r"c:\apps\chat\chat.exe", r"c:\apps\chat\helper.exe"];
        let families = families(&all, &known);
        assert_eq!(numbers(find(&families, "store.exe")), [2]);
        assert_eq!(numbers(find(&families, "chat.exe")), [3, 4]);
        assert!(matches!(find(&families, "chat.exe").starter, Starter::Program(store) if store.id.number == 2));
    }

    #[test]
    fn someone_started_every_program() {
        const MINUTE: u64 = 60 * 10_000_000;
        let started_at =
            |minute: u64, part: Part| Part { id: Identity { started: minute * MINUTE, ..part.id }, ..part };
        let all = [
            started_at(0, part(1, 0, SHELL)),
            started_at(1, part(2, 1, r"c:\apps\early\early.exe")),
            started_at(9, part(3, 1, r"c:\apps\late\late.exe")),
            started_at(9, part(4, 99, r"c:\apps\orphan\orphan.exe")),
            started_at(0, Part { is_service: true, ..part(5, 0, r"c:\windows\system32\svchost.exe") }),
            started_at(9, part(6, 5, r"c:\apps\timed\timed.exe")),
        ];
        let families = families(&all, &[]);
        assert!(matches!(find(&families, "early.exe").starter, Starter::SignIn));
        assert!(matches!(find(&families, "late.exe").starter, Starter::User));
        assert!(matches!(find(&families, "orphan.exe").starter, Starter::Unknown));
        assert!(matches!(find(&families, "timed.exe").starter, Starter::Unknown));
    }

    #[test]
    fn traces_tell_own_files_from_others() {
        let chat = Part { maker: "Chat Inc.".into(), ..part(2, 1, r"c:\apps\chat\app-1.2.3\chat.exe") };
        let all = [part(1, 0, SHELL), chat, part(3, 2, r"c:\web view\view.exe"), part(4, 1, r"c:\apps\a\a.exe")];
        let traces = find(&families(&all, &[]), "chat.exe").traces(&all);
        assert_eq!((traces.own, traces.makers), (vec![all[1].path.clone().unwrap()], vec!["Chat Inc.".to_string()]));
        assert_eq!(traces.others, [SHELL, r"c:\apps\a\a.exe"]);
    }

    #[test]
    fn a_store_is_in_use_while_its_game_runs() {
        let game = |parent| Part { on_taskbar: true, ..part(3, parent, r"d:\steamapps\common\game\game.exe") };
        for parent in [2, 99] {
            let all = [part(1, 0, SHELL), part(2, 1, r"c:\steam\steam.exe"), game(parent)];
            let families = families(&all, &[]);
            assert_eq!(numbers(find(&families, "steam.exe")), [2]);
            assert_eq!(find(&families, "steam.exe").used_for(), Use::StartedOther);
            assert_eq!(find(&families, "game.exe").used_for(), Use::Nothing);
        }
    }

    #[test]
    fn a_reused_number_is_nobodys_parent() {
        // The real parent ended, and a newer process got its number.
        let mut child = part(3, 4, r"c:\apps\chat\helper.exe");
        child.id.started = 2;
        let all = [part(1, 0, SHELL), child, part(4, 1, r"c:\apps\music\music.exe")];
        assert_eq!(numbers(find(&families(&all, &[]), "music.exe")), [4]);
    }

    #[test]
    fn a_circle_of_parents_ends() {
        let mut first = part(2, 3, r"c:\apps\a\a.exe");
        first.id.started = 3;
        let all = [first, part(3, 2, r"c:\apps\b\b.exe")];
        assert_eq!(families(&all, &[]).iter().map(|family| family.parts.len()).sum::<usize>(), 2);
    }

    #[test]
    fn one_untouchable_part_protects_the_whole_program() {
        let guard = Part { privileged: true, ..part(3, 2, r"c:\apps\chat\guard.exe") };
        let all = [part(1, 0, SHELL), part(2, 1, r"c:\apps\chat\chat.exe"), guard];
        assert_eq!(find(&families(&all, &[]), "chat.exe").limits(&[]), Limits::LeftAlone);
        // But a helper that Microsoft made does not turn a program into a part of Windows.
        let view = Part { maker: "Microsoft Corporation".into(), ..part(3, 2, r"c:\web view\view.exe") };
        let all = [part(1, 0, SHELL), part(2, 1, r"c:\apps\chat\chat.exe"), view];
        assert_eq!(find(&families(&all, &[]), "chat.exe").limits(&[]), Limits::None);
    }

    #[test]
    fn the_most_obvious_use_comes_first() {
        let used_for = |change: fn(&mut Part)| {
            let mut own = part(2, 1, r"c:\apps\chat\chat.exe");
            change(&mut own);
            let all = [part(1, 0, SHELL), own];
            let used_for = find(&families(&all, &[]), "chat.exe").used_for();
            used_for
        };
        assert_eq!(used_for(|_| {}), Use::Nothing);
        assert_eq!(used_for(|part| part.cores = 0.36), Use::Busy);
        assert_eq!(used_for(|part| part.traffic = 5e6), Use::Busy);
        assert_eq!(used_for(|part| part.owns_clipboard = true), Use::Clipboard);
        assert_eq!(used_for(|part| (part.has_sound, part.cores) = (true, 1.0)), Use::Sound);
        assert_eq!(used_for(|part| (part.has_sound, part.on_screen) = (true, true)), Use::OnScreen);
    }

    #[test]
    fn only_a_shell_runs_commands() {
        for (helper, used_for) in [("pwsh.exe", Use::Commands), ("conhost.exe", Use::Nothing)] {
            let helper = part(3, 2, &format!(r"c:\windows\system32\{helper}"));
            let all = [part(1, 0, SHELL), part(2, 1, r"c:\apps\term\term.exe"), helper];
            assert_eq!(find(&families(&all, &[]), "term.exe").used_for(), used_for);
        }
    }

    #[test]
    fn the_name_comes_from_the_largest_part() {
        const PACKAGE: &str = r"c:\program files\windowsapps\some.music_1.2.0_x64__abc";
        let named = |number, parent, file: &str, name: &str, memory| {
            let path = format!(r"{PACKAGE}\{file}");
            Part { description: name.into(), memory, ..part(number, parent, &path) }
        };
        let helper = Part { memory: 500, description: "Web view".into(), ..part(4, 3, r"c:\web view\view.exe") };
        let all = [
            part(1, 0, SHELL),
            named(2, 1, "launcher.exe", "Music Launcher", 1),
            named(3, 2, "music.exe", "Music", 90),
            helper,
        ];
        assert_eq!(families(&all, &[]).iter().map(Family::name).collect::<Vec<_>>()[1], "Music");
    }
}
