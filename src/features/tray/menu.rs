use crate::platform::{screen, wide};
use std::ptr::null;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    ShowOrHide,
    Programs,
    Settings,
    LeftEdge,
    OverFullScreen,
    StartWithWindows,
    Restart,
    Quit,
}

/// Which items have a tick.
pub struct Checked {
    pub open: bool,
    pub left_edge: bool,
    pub over_full_screen: bool,
    pub start_with_windows: bool,
}

/// Shows the menu at the mouse and waits for a choice.
pub fn show(owner: HWND, checked: Checked) -> Option<Choice> {
    let items = [
        (Choice::ShowOrHide, if checked.open { "Hide" } else { "Open" }, false),
        (Choice::Programs, "Programs", false),
        (Choice::Settings, "Settings", false),
        (Choice::LeftEdge, "Left screen edge", checked.left_edge),
        (Choice::OverFullScreen, "Show over full-screen apps", checked.over_full_screen),
        (Choice::StartWithWindows, "Start with Windows", checked.start_with_windows),
        (Choice::Restart, "Restart", false),
        (Choice::Quit, "Quit", false),
    ];
    let picked = unsafe {
        let menu = CreatePopupMenu();
        for (id, (_, text, ticked)) in items.iter().enumerate() {
            let flags = MF_STRING | if *ticked { MF_CHECKED } else { 0 };
            AppendMenuW(menu, flags, id + 1, wide(text).as_ptr());
        }
        let at = screen::cursor();
        // Without this, the menu stays open when the user clicks elsewhere.
        SetForegroundWindow(owner);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, owner, null());
        PostMessageW(owner, WM_NULL, 0, 0);
        DestroyMenu(menu);
        picked as usize
    };
    items.get(picked.wrapping_sub(1)).map(|item| item.0)
}
