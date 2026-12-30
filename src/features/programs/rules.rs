//! What must be left alone, whatever the user picks and whatever a saved file says.

use super::path::words;
use super::Part;

/// What Zervitor may do with a program, the least first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Limits {
    /// Not even listed.
    LeftAlone,
    /// Others would hang waiting for it while it is paused.
    CloseOnly,
    None,
}

/// Security, cheat protection, and everything that serves the mouse, the keyboard, sound, the
/// desktop or the hardware. Without these, the PC itself would feel broken. Found as whole
/// words in the path, the maker and the description.
#[rustfmt::skip]
const LEFT_ALONE: &[&str] = &[
    "zervitor",
    "auspex",
    // Security
    "defender", "malwarebytes", "bitdefender", "kaspersky", "eset", "avast", "avg", "avira", "norton", "mcafee",
    "sophos", "crowdstrike", "sentinelone", "trend micro", "f secure", "webroot", "glasswire", "simplewall",
    "1password", "bitwarden", "keepassxc", "keepass", "dashlane", "yubico", "gnupg", "gpg4win",
    // Private networks, and the way in for someone who uses this PC from afar
    "vpn", "nordvpn", "expressvpn", "surfshark", "mullvad", "protonvpn", "openvpn", "wireguard", "tailscale",
    "zerotier", "warp", "globalprotect", "forticlient", "teamviewer", "anydesk", "rustdesk", "parsec", "sunshine",
    // Cheat protection
    "vanguard", "easyanticheat", "easy anti cheat", "battleye", "faceit", "esea", "punkbuster",
    // Mouse, keyboard, pen and hotkeys
    "logitech", "lghub", "logi", "razer", "corsair", "icue", "steelseries", "wooting", "hyperx", "roccat", "glorious",
    "keychron", "wacom", "huion", "xp pen", "xppen", "elgato", "stream deck", "synaptics", "elan", "autohotkey",
    "powertoys", "x mouse", "ds4windows", "rewasd", "joytokey", "espanso", "kanata", "synergy", "barrier",
    "tobii", "talon", "nvda", "jaws",
    // Sound
    "realtek", "nahimic", "dolby", "dts", "voicemeeter", "vb audio", "equalizer", "equalizerapo", "soundswitch",
    "eartrumpet", "steelseries sonar", "focusrite", "krisp", "fxsound",
    // The desktop itself
    "wallpaper engine", "wallpaper", "rainmeter", "lively", "windhawk", "explorerpatcher", "startallback", "stardock",
    "displayfusion", "komorebi", "glazewm", "translucenttb", "twinkle tray", "f lux",
    // Hardware
    "nvidia", "amd", "advanced micro devices", "intel", "asus", "asustek", "msi", "micro star", "gigabyte", "asrock",
    "nzxt", "lian li", "thermaltake", "deepcool", "signalrgb", "openrgb", "fancontrol", "fan control", "afterburner",
    "rtss", "rivatuner", "hwinfo", "hwinfo64", "aida64", "argus",
];

/// They show files that are not really on the disk. While one is paused, File Explorer and
/// every other program that opens such a file waits.
const SERVE_FILES: &[&str] = &[
    "googledrivefs",
    "onedrive",
    "dropbox",
    "icloud",
    "iclouddrive",
    "box drive",
    "pcloud",
    "megasync",
    "nextcloud",
    "owncloud",
    "proton drive",
    "rclone",
    "mountain duck",
    "cryptomator",
    "raidrive",
    "netdrive",
    "crossdevice",
];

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

fn has(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| text[..at].ends_with(' ') && text[at + word.len()..].starts_with(' '))
}

/// The path without the name of the user, who may be called like something in the lists.
fn own_path(path: &str) -> &str {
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

/// What rules out a part of a program, whatever it is called.
pub fn is_untouchable(part: &Part) -> bool {
    part.path.is_none() || part.is_own || part.privileged || part.critical || part.has_hotkeys
}

/// What the names of a program say, from the process that started its other parts. `synced`
/// are the names under which programs told Windows that they show files from elsewhere.
pub fn limits(root: &Part, synced: &[String]) -> Limits {
    let Some(path) = &root.path else { return Limits::LeftAlone };
    let says = words(&format!("{} {} {}", own_path(path), root.maker, root.description).to_lowercase());
    let is_microsoft = has(&says, "microsoft") || has(&says, "microsoftwindows");
    if is_in_windows(path)
        || LEFT_ALONE.iter().any(|word| has(&says, word))
        || is_microsoft && optional_microsoft(path).is_none()
    {
        return Limits::LeftAlone;
    }
    if SERVE_FILES.iter().copied().chain(synced.iter().map(String::as_str)).any(|word| has(&says, word)) {
        return Limits::CloseOnly;
    }
    Limits::None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(path: &str, maker: &str) -> Part {
        Part { path: Some(path.into()), maker: maker.into(), ..Default::default() }
    }

    #[test]
    fn ordinary_programs_are_free() {
        for (path, maker) in [
            (r"c:\users\me\appdata\local\chat\app-1.0.9\chat.exe", "Chat Inc."),
            (r"c:\program files\windowsapps\some.music_1.2.3_x64__abc\music.exe", "Music Ltd"),
            (r"c:\program files\windowsapps\microsoft.yourphone_1.2.3_x64__8wek\phoneexperiencehost.exe", ""),
            (r"c:\program files (x86)\microsoft\edge\application\msedge.exe", "Microsoft Corporation"),
            // Only whole words count: this is not Eset, nor Intel.
            (r"c:\apps\reset\reset.exe", "Intelligent Tools"),
            // Nor is it the name of the user.
            (r"c:\users\razer\appdata\local\notes\notes.exe", ""),
        ] {
            assert_eq!(limits(&part(path, maker), &[]), Limits::None, "{path}");
        }
    }

    #[test]
    fn what_the_pc_needs_is_left_alone() {
        for (path, maker) in [
            (r"c:\windows\system32\ctfmon.exe", "Microsoft Corporation"),
            (r"c:\windows\explorer.exe", "Microsoft Corporation"),
            (r"c:\program files\windowsapps\microsoft.windowsterminal_1.2_x64__8wek\wt.exe", ""),
            (
                r"c:\program files (x86)\microsoft\edgewebview\application\1.2\msedgewebview2.exe",
                "Microsoft Corporation",
            ),
            (r"c:\programdata\microsoft\windows defender\platform\4.18\helper.exe", "Microsoft Corporation"),
            (r"c:\program files\windowsapps\microsoftwindows.client.webexperience_5.1_x64__cw5n\widgets.exe", ""),
            (r"c:\program files\windowsapps\amdradeonsoftware_10.2_x64__0a93\host.exe", "Advanced Micro Devices, Inc."),
            (r"c:\program files\riot vanguard\vgtray.exe", "Riot Games, Inc."),
            (r"c:\program files\lghub\system_tray\lghub_system_tray.exe", "Logitech, Inc."),
            (r"c:\program files\soundswitch\soundswitch.exe", "SoundSwitch"),
            (r"c:\program files\some vpn\client.exe", ""),
            (r"d:\steamapps\common\wallpaper_engine\wallpaper64.exe", ""),
            (r"c:\tools\auspex.exe", ""),
            (r"c:\tools\zervitor.exe", ""),
            (r"c:\tools\zervitor-arm64.exe", ""),
        ] {
            assert_eq!(limits(&part(path, maker), &[]), Limits::LeftAlone, "{path}");
        }
    }

    #[test]
    fn whoever_serves_files_is_never_paused() {
        let drive = part(r"c:\program files\google\drive file stream\135.0.1.0\googledrivefs.exe", "Google LLC.");
        assert_eq!(limits(&drive, &[]), Limits::CloseOnly);
        let other = part(r"c:\program files\cloudy\cloudy.exe", "");
        assert_eq!(limits(&other, &[]), Limits::None);
        assert_eq!(limits(&other, &["cloudy".into()]), Limits::CloseOnly);
    }

    #[test]
    fn some_facts_rule_out_anything() {
        let free = part(r"c:\apps\chat\chat.exe", "");
        assert!(!is_untouchable(&free));
        assert!(is_untouchable(&Part { path: None, ..free.clone() }));
        assert!(is_untouchable(&Part { is_own: true, ..free.clone() }));
        assert!(is_untouchable(&Part { privileged: true, ..free.clone() }));
        assert!(is_untouchable(&Part { critical: true, ..free.clone() }));
        assert!(is_untouchable(&Part { has_hotkeys: true, ..free }));
    }
}
