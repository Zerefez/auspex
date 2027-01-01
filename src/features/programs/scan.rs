use super::path::words;
use super::system::is_in_windows;
use super::Part;
use crate::platform::file_info::{self, FileInfo};
use crate::platform::processes::{self, Identity, Process, Traits};
use crate::platform::registry::{Key, Root};
use crate::platform::{sound, windows, Handle};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Finds out what runs. Remembers what can't change, since asking for that takes the longest.
#[derive(Default)]
pub struct Scanner {
    traits: HashMap<Identity, Option<Traits>>,
    files: HashMap<String, FileInfo>,
    last: Option<Last>,
    sound: sound::Listener,
    /// The names under which programs told Windows that they show files from elsewhere.
    pub synced: Vec<String>,
}

/// The totals of an earlier scan, to see what was used since.
struct Last {
    at: Instant,
    totals: HashMap<Identity, (u64, u64)>,
}

/// The numbers of the processes that have windows of a kind.
#[derive(Default)]
struct WithWindows {
    on_screen: HashSet<u32>,
    on_taskbar: HashSet<u32>,
    hotkeys: HashSet<u32>,
}

impl WithWindows {
    fn look() -> Self {
        // Scripts for hotkeys and mouse buttons, also when they were made into a program.
        const HOTKEY_TOOL: &str = "AutoHotkey";
        let mut with = WithWindows::default();
        for window in windows::all() {
            let process = window.process();
            if window.is_on_screen() {
                with.on_screen.insert(process);
            }
            if window.is_on_taskbar() {
                with.on_taskbar.insert(process);
            }
            if window.class() == HOTKEY_TOOL {
                with.hotkeys.insert(process);
            }
        }
        with
    }
}

impl Scanner {
    /// What each process used since the last scan is only known from the second one on.
    pub fn scan(&mut self) -> Vec<Part> {
        let all = processes::list();
        let own = std::process::id();
        let session = all.iter().find(|process| process.id.number == own).map(|process| process.session);
        let windows = WithWindows::look();
        let with_sound = self.sound.active();
        let clipboard = windows::clipboard_owner();

        self.synced = synced_names();

        let mut parts = Vec::with_capacity(all.len());
        for process in &all {
            let number = process.id.number;
            let (cores, traffic) = self.last.as_ref().map_or((0.0, 0.0), |last| last.used_since(process));
            let mut part = Part {
                id: process.id,
                parent: process.parent,
                is_service: Some(process.session) != session,
                is_own: number == own,
                memory: process.memory,
                cores,
                traffic,
                on_screen: windows.on_screen.contains(&number),
                on_taskbar: windows.on_taskbar.contains(&number),
                has_hotkeys: windows.hotkeys.contains(&number),
                has_sound: with_sound.contains(&number),
                owns_clipboard: clipboard == Some(number),
                ..Default::default()
            };
            if !part.is_service {
                self.describe(&mut part);
                // One that has ended in the meantime looks as if Windows protected it.
                if part.path.is_none() && !processes::is_running(part.id) {
                    continue;
                }
            }
            parts.push(part);
        }
        // Windows counts in steps of a sixty-fourth of a second, too coarse for a short time.
        const LONG_ENOUGH: Duration = Duration::from_secs(1);
        if self.last.as_ref().is_none_or(|last| last.at.elapsed() >= LONG_ENOUGH) {
            let totals = all.iter().map(|process| (process.id, (process.busy_time, process.traffic))).collect();
            self.last = Some(Last { at: Instant::now(), totals });
        }
        let running: HashSet<_> = all.iter().map(|process| process.id).collect();
        self.traits.retain(|id, _| running.contains(id));
        parts
    }

    fn describe(&mut self, part: &mut Part) {
        let ask = || processes::traits(&processes::open(part.id, 0)?);
        let Some(traits) = self.traits.entry(part.id).or_insert_with(ask) else { return };
        let path = traits.path.to_lowercase();
        // The files of Windows are ruled out anyway, and reading one takes time.
        if !is_in_windows(&path) {
            let file = self.files.entry(path.clone()).or_insert_with(|| file_info::read(&traits.path));
            part.description = file.description.clone();
            part.maker = file.maker.clone();
        }
        part.privileged = traits.privileged;
        part.critical = traits.critical;
        part.path = Some(path);
    }
}

/// "OneDrive!S-1-5-21-1234!Personal" is one of them.
fn synced_names() -> Vec<String> {
    let list = Key::open(Root::Pc, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SyncRootManager");
    let names = list.iter().flat_map(Key::keys).map(|key| key.split('!').next().unwrap_or_default().to_lowercase());
    // The rules compare whole words.
    names.map(|name| words(&name).trim().to_string()).filter(|name| !name.is_empty()).collect()
}

impl Part {
    /// Whether a process that was opened for an action is what the scan found. The number
    /// alone does not say that, nor does a file that only the scan looked at.
    pub fn is_still(&self, process: &Handle) -> bool {
        let is_same = |traits: Traits| Some(traits.path.to_lowercase()) == self.path;
        let traits = processes::traits(process).filter(|traits| !traits.privileged && !traits.critical);
        traits.is_some_and(is_same)
    }
}

impl Last {
    /// Processor cores and bytes a second.
    fn used_since(&self, process: &Process) -> (f64, f64) {
        const STEPS_PER_SECOND: f64 = 1e7;
        let seconds = self.at.elapsed().as_secs_f64();
        // Something new has done all of its work since then.
        let (busy_time, traffic) = self.totals.get(&process.id).copied().unwrap_or_default();
        let busy = process.busy_time.saturating_sub(busy_time) as f64 / STEPS_PER_SECOND;
        (busy / seconds, process.traffic.saturating_sub(traffic) as f64 / seconds)
    }
}
