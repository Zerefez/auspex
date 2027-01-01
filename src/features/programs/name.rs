//! What to call a program in the list.

use super::path::file_name;
use super::system::better_name;
use super::Part;
use crate::design_system::Canvas;

/// The name it gives itself, if there is one that can be drawn, or that of its file.
pub fn name(part: &Part) -> String {
    let path = part.path.as_deref().unwrap_or_default();
    if let Some(name) = better_name(path) {
        return name.into();
    }
    let own = part.description.replace(['®', '™', '©'], "");
    let own = own.split_whitespace().collect::<Vec<_>>().join(" ");
    if !own.is_empty() && Canvas::can_draw(&own) {
        // Some explain themselves after a dash, and some give the name of their file.
        let own = own.split_once(" - ").map_or(own.as_str(), |(name, _)| name);
        return own.strip_suffix(".exe").unwrap_or(own).into();
    }
    let file = file_name(path).trim_end_matches(".exe");
    let mut letters = file.chars();
    letters.next().map_or("Unnamed".into(), |first| first.to_uppercase().chain(letters).collect())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_what_it_is() {
        for (path, description, expected) in [
            (r"c:\apps\music\music.exe", "Music", "Music"),
            (r"c:\apps\info\info64.exe", "Info® 64  (x64)", "Info 64 (x64)"),
            (r"c:\apps\model app.exe", "", "Model app"),
            (r"c:\apps\chat\chat.exe", "聊天", "Chat"),
            (r"c:\apps\term\term.exe", "Term - A Terminal for Everyone", "Term"),
            (r"c:\apps\part\service.exe", "PartService.exe", "PartService"),
            (r"c:\program files\windowsapps\microsoft.yourphone_1.2.3_x64__8\host.exe", "", "Phone Link"),
            ("", "", "Unnamed"),
        ] {
            let part = Part { path: Some(path.into()), description: description.into(), ..Default::default() };
            assert_eq!(name(&part), expected);
        }
    }
}
