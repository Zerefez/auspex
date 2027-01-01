//! What Linux desktops and their programs are called, and where they live.

use super::rules::Limits;

pub const SEPARATOR: char = '/';

/// What starts programs because the user wants it. It runs from the time of signing in.
#[rustfmt::skip]
pub const DESKTOP: &[&str] = &[
    "gnome-shell", "plasmashell", "krunner", "xfce4-panel", "xfdesktop", "cinnamon", "mate-panel", "lxqt-panel",
    "budgie-panel", "systemd",
];

/// Who it was, if a program started when the user signed in.
pub const SIGN_IN: &str = "the desktop";

pub const STEAM_ITSELF: &[&str] = &["steam", "steam.sh"];

/// What starts programs for the user or for the desktop, and has nothing to do with them after.
#[rustfmt::skip]
pub const LAUNCHERS: &[&str] = &[
    "systemd", "init", "gnome-shell", "gnome-session", "gnome-session-binary", "gnome-session-service", "plasmashell",
    "plasma_session", "ksmserver", "startplasma-x11", "startplasma-wayland", "kded5", "kded6", "krunner", "kwin_x11",
    "kwin_wayland", "xfce4-session", "xfce4-panel", "xfdesktop", "xfwm4", "cinnamon", "cinnamon-session", "mate-session",
    "mate-panel", "lxqt-session", "lxqt-panel", "budgie-panel", "budgie-wm", "openbox", "i3", "sway", "Hyprland",
    "dbus-daemon", "dbus-broker", "dbus-broker-launch", "dbus-run-session", "xdg-desktop-portal", "rofi", "wofi",
];

/// A program with one of these runs commands. Nobody but the user knows whether they matter.
pub const SHELLS: &[&str] = &["sh", "bash", "dash", "zsh", "fish", "ksh", "nu", "pwsh", "tmux", "screen"];

/// They open pages and files with any program, which does not need them after that.
#[rustfmt::skip]
pub const OPENERS: &[&str] = &[
    "chrome", "chromium", "msedge", "firefox", "firefox-bin", "brave", "opera", "vivaldi-bin", "epiphany",
    "nautilus", "dolphin", "thunar", "Thunar", "nemo", "caja", "pcmanfm", "pcmanfm-qt",
];

/// Folders that many unrelated programs share.
#[rustfmt::skip]
pub const SHARED: &[&str] = &[
    "", "usr", "local", ".local", "share", "libexec", "sbin", "games", "opt", "home", "etc", "tmp", "var", "mnt", "media", "srv", "x86_64-linux-gnu",
    "aarch64-linux-gnu", "Applications", "Downloads", "Desktop", "Documents",
];

/// Folders within a program's own, for one version or one kind of processor.
pub const INNER: &[&str] = &["bin", "lib", "lib64", "application", "current", "resources", "program", "dist"];

/// Programs from Flatpak and Snap are in a sandbox, where their files are somewhere else. The
/// paths here begin with these instead, followed by the name of the program.
pub const FLATPAK: &str = "/flatpak/";
pub const SNAP: &str = "/snap/";

const STEAM: &str = "/steamapps/common/";

/// The desktop itself, input, sound, and everything that other programs wait for.
#[rustfmt::skip]
pub const LEFT_ALONE: &[&str] = &[
    "gnome shell", "gnome session", "plasmashell", "kwin", "kded5", "kded6", "krunner", "xfwm4", "xfdesktop",
    "xfce4 panel", "xfce4 session", "cinnamon", "mate panel", "marco", "lxqt panel", "budgie", "mutter", "openbox",
    "i3", "sway", "hyprland", "picom", "compton", "waybar", "polybar", "conky", "plank", "latte dock", "xwayland",
    "ibus", "fcitx", "fcitx5", "onboard", "orca", "solaar", "piper", "ckb next", "input remapper", "polychromatic",
    "sxhkd", "xbindkeys", "autokey", "ulauncher", "albert",
    "pipewire", "pulseaudio", "wireplumber", "easyeffects", "jamesdsp", "qpwgraph", "pavucontrol",
    "kdeconnect", "gsconnect", "blueman", "keyring", "kwallet", "seahorse", "polkit", "prompting client", "portal", "gvfs", "akonadi",
    "evolution data server", "dunst", "mako", "redshift", "gammastep", "coolercontrol", "lact", "corectrl",
    "gnome settings", "systemsettings",
];

pub fn is_steam_game(path: &str) -> bool {
    path.contains(STEAM)
}

/// The folder of one program within that of its store: "/snap/firefox".
pub fn library_folder(path: &str) -> Option<&str> {
    store_folder(path).or_else(|| {
        let start = path.find(STEAM)? + STEAM.len();
        Some(&path[..start + path[start..].find(SEPARATOR)?])
    })
}

/// The same for the stores whose programs count as one, whichever of their files runs.
pub fn store_folder(path: &str) -> Option<&str> {
    let store = [FLATPAK, SNAP].into_iter().find(|store| path.starts_with(store))?;
    let length = path[store.len()..].find(SEPARATOR).unwrap_or(path.len() - store.len());
    Some(&path[..store.len() + length])
}

/// Whether a user keeps everything in this folder, and not only one program.
pub fn is_of_user(folder: &str) -> bool {
    folder == "/root" || folder.strip_prefix("/home/").is_some_and(|name| !name.contains(SEPARATOR))
}

/// The path without the name of the user, who may be called like something in the lists.
pub fn own_path(path: &str) -> &str {
    let rest = path.strip_prefix("/home/").and_then(|rest| rest.split_once(SEPARATOR));
    rest.map_or(path, |(_, rest)| rest)
}

/// Programs say their names well enough here.
pub fn better_name(_path: &str) -> Option<&'static str> {
    None
}

/// The lists say it all.
pub fn limits(_path: &str, _says: &str) -> Limits {
    Limits::None
}

#[cfg(test)]
mod tests {
    use super::super::family::{families, Starter};
    use super::super::path::{is_part_of, key};
    use super::super::{rules, Part, Use};
    use super::*;
    use crate::platform::processes::Identity;

    #[test]
    fn stores_give_each_program_a_folder() {
        assert_eq!(library_folder("/snap/firefox/4848/usr/lib/firefox/firefox"), Some("/snap/firefox"));
        assert_eq!(library_folder("/flatpak/org.music"), Some("/flatpak/org.music"));
        assert_eq!(
            library_folder("/home/me/.steam/steamapps/common/a game/x"),
            Some("/home/me/.steam/steamapps/common/a game")
        );
        assert_eq!(library_folder("/usr/bin/feh"), None);
        assert_eq!(key("/snap/firefox/4848/usr/lib/firefox/firefox"), "/snap/firefox");
        assert_eq!(key("/opt/chat-1.2.3/chat"), "/opt/chat-*/chat");
    }

    #[test]
    fn programs_in_shared_folders_are_strangers() {
        for (path, other, is_part) in [
            ("/usr/lib/firefox/crashhelper", "/usr/lib/firefox/firefox", true),
            ("/usr/share/code/bin/code", "/usr/share/code/code", true),
            ("/opt/google/chrome/chrome", "/opt/google/chrome/google-chrome", true),
            ("/opt/google/earth/earth", "/opt/google/chrome/chrome", false),
            ("/usr/bin/feh", "/usr/bin/vim", false),
            ("/usr/lib/x86_64-linux-gnu/one", "/usr/lib/x86_64-linux-gnu/two", false),
            ("/home/me/.local/bin/one", "/home/me/.local/bin/two", false),
            ("/home/me/one", "/home/me/two", false),
            ("/tmp/one", "/tmp/two", false),
            ("/tmp/one.sh", "/tmp/tool/two", false),
            ("/flatpak/org.music/app/bin/music", "/flatpak/org.music/usr/bin/bwrap", true),
            ("/flatpak/org.music/app/bin/music", "/flatpak/org.chat/app/bin/chat", false),
        ] {
            assert_eq!(is_part_of(path, other), is_part, "{path} and {other}");
        }
    }

    fn part(number: u32, parent: u32, path: &str) -> Part {
        let id = Identity { number, started: u64::from(number) };
        Part { id, parent, path: Some(path.into()), ..Default::default() }
    }

    #[test]
    fn what_the_desktop_needs_is_left_alone() {
        for (path, expected) in [
            ("/usr/bin/gnome-shell", Limits::LeftAlone),
            ("/usr/lib/ibus/ibus-daemon", Limits::LeftAlone),
            ("/opt/1Password/1password", Limits::LeftAlone),
            ("/home/me/.local/bin/zervitor", Limits::LeftAlone),
            ("/home/razer/bin/notes", Limits::None),
            ("/usr/bin/nextcloud", Limits::CloseOnly),
            ("/usr/lib/firefox/firefox", Limits::None),
        ] {
            assert_eq!(rules::limits(&part(2, 1, path), &[]), expected, "{path}");
        }
        let in_terminal = Part { has_terminal: true, ..part(2, 1, "/usr/bin/feh") };
        assert_eq!(rules::limits(&in_terminal, &[]), Limits::CloseOnly);
    }

    #[test]
    fn programs_are_told_apart_and_helpers_are_not_listed() {
        let button = |part: Part| Part { on_taskbar: true, ..part };
        let all = [
            part(1, 0, "/usr/lib/systemd/systemd"),
            part(10, 1, "/usr/bin/xfce4-panel"),
            button(part(20, 10, "/usr/lib/firefox/firefox")),
            part(21, 20, "/usr/lib/firefox/firefox"),
            button(part(30, 1, "/usr/share/one/one.py")),
            button(part(40, 1, "/usr/share/two/two.py")),
            button(part(50, 10, "/usr/bin/xterm")),
            part(51, 50, "/usr/bin/bash"),
            button(part(52, 51, "/usr/bin/feh")),
            Part { is_unknown: true, ..part(60, 1, "/usr/libexec/some-helper") },
        ];
        let families = families(&all, &[]);
        let of = |path: &str| families.iter().find(|family| family.key == path).expect(path);
        let parts = |path| of(path).parts.iter().map(|part| part.id.number).collect::<Vec<_>>();
        assert_eq!(parts("/usr/lib/firefox/firefox"), [20, 21]);
        assert_eq!(parts("/usr/share/one/one.py"), [30]);
        assert_eq!(parts("/usr/share/two/two.py"), [40]);
        assert_eq!(parts("/usr/bin/xterm"), [50, 51]);
        assert_eq!(parts("/usr/bin/feh"), [52]);
        assert_eq!(of("/usr/bin/xterm").used_for(), Use::Commands);
        assert_eq!(of("/usr/libexec/some-helper").limits(&[]), Limits::LeftAlone);
        assert!(matches!(of("/usr/lib/firefox/firefox").starter, Starter::SignIn));
    }
}
