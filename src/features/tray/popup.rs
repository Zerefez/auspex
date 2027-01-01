use super::menu::{items, Checked, Choice};
use crate::platform::{screen, wide};
use std::ptr::null;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Shows the menu at the mouse and waits for a choice.
pub fn show(owner: HWND, checked: Checked) -> Option<Choice> {
    let items = items(&checked);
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
