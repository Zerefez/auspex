//! The windows of all programs.

use super::wide;
use std::collections::HashSet;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::System::DataExchange::GetClipboardOwner;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetAncestor, GetClassNameW, GetForegroundWindow, GetWindowLongW,
    GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindow,
    IsWindowVisible, PostMessageW, SendMessageTimeoutW, SendNotifyMessageW, WindowFromPoint, ENDSESSION_CLOSEAPP,
    GA_ROOT, GWL_EXSTYLE, SMTO_ABORTIFHUNG, WM_CLOSE, WM_ENDSESSION, WM_QUERYENDSESSION, WS_EX_TOOLWINDOW,
};

/// For the messages about ending: only this program ends, not the whole PC.
const WITHOUT_SHUTDOWN: isize = ENDSESSION_CLOSEAPP as isize;

/// Top-level only, so not the buttons and lists inside.
#[derive(Clone, Copy)]
pub struct Window(HWND);

/// From front to back.
pub fn all() -> Vec<Window> {
    unsafe extern "system" fn add(window: HWND, all: LPARAM) -> i32 {
        (*(all as *mut Vec<Window>)).push(Window(window));
        1
    }
    let mut all = Vec::with_capacity(512);
    unsafe { EnumWindows(Some(add), &raw mut all as LPARAM) };
    all
}

/// The numbers of all processes that have something on the screen.
pub fn processes_on_screen() -> HashSet<u32> {
    all().into_iter().filter(|window| window.is_on_screen()).map(|window| window.process()).collect()
}

/// The numbers of all processes that have a window of this kind, by the name that programs give
/// it. Far less work than to ask every window for its kind.
pub fn processes_with(kind: &str) -> HashSet<u32> {
    let kind = wide(kind);
    let (mut found, mut last) = (HashSet::new(), null_mut());
    loop {
        let window = unsafe { FindWindowExW(null_mut(), last, kind.as_ptr(), null()) };
        if !window.is_null() {
            found.insert(Window(window).process());
        } else if last.is_null() || unsafe { IsWindow(last) } != 0 {
            return found;
        }
        // From the start again if the last one closed in the meantime.
        last = window;
    }
}

/// The window that the user works in. `None` while Windows waits for a program to take its
/// place there, and while the PC is locked.
pub fn in_front() -> Option<Window> {
    let window = unsafe { GetForegroundWindow() };
    (!window.is_null()).then_some(Window(window))
}

/// The one that would get a click at this place of the screen.
pub fn at((x, y): (i32, i32)) -> Option<Window> {
    let window = unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) };
    (!window.is_null()).then_some(Window(window))
}

/// The main one, which the user goes to other programs from.
pub fn taskbar() -> Option<Window> {
    let window = unsafe { FindWindowW(wide("Shell_TrayWnd").as_ptr(), null()) };
    (!window.is_null()).then_some(Window(window))
}

/// Asks a window to close, by the name that its program gave this kind of window. Does not
/// wait for it.
pub fn close(kind: &str) {
    let window = unsafe { FindWindowW(wide(kind).as_ptr(), null()) };
    if !window.is_null() {
        unsafe { PostMessageW(window, WM_CLOSE, 0, 0) };
    }
}

/// The number of the process whose text or picture was copied last.
pub fn clipboard_owner() -> Option<u32> {
    let owner = unsafe { GetClipboardOwner() };
    (!owner.is_null()).then(|| Window(owner).process())
}

impl Window {
    /// The number of the process it belongs to.
    pub fn process(self) -> u32 {
        let mut number = 0;
        unsafe { GetWindowThreadProcessId(self.0, &mut number) };
        number
    }

    /// The user can see it, or could if no other window were in front of it.
    pub fn is_on_screen(self) -> bool {
        let shown = unsafe { IsWindowVisible(self.0) != 0 && IsIconic(self.0) == 0 };
        shown && !self.is_cloaked() && self.has_size()
    }

    /// It has its own button on the taskbar, so it is what the user knows as a program.
    pub fn is_on_taskbar(self) -> bool {
        unsafe {
            IsWindowVisible(self.0) != 0
                && GetWindowTextLengthW(self.0) > 0
                && GetWindowLongW(self.0, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
        }
    }

    /// The taskbar, the tray or the start menu, from where the user can go to any program.
    pub fn is_shell(self) -> bool {
        const SHELL: [&str; 5] = [
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "TopLevelWindowForOverflowXamlIsland",
            "NotifyIconOverflowWindow",
            "Windows.UI.Core.CoreWindow",
        ];
        SHELL.contains(&self.class().as_str())
    }

    /// It has not reacted to the user for some seconds.
    pub fn is_hanging(self) -> bool {
        unsafe { IsHungAppWindow(self.0) != 0 }
    }

    /// Asks whether its program can end now, as Windows does before it shuts down. `None` if
    /// there is no answer in time.
    pub fn can_end(self) -> Option<bool> {
        self.send(WM_QUERYENDSESSION, 0).map(|answer| answer != 0)
    }

    /// Tells it that its program ends now, and waits until it has done what it has to.
    pub fn tell_it_ends(self) {
        self.send(WM_ENDSESSION, 1);
    }

    /// Takes the question back.
    pub fn tell_it_stays(self) {
        unsafe { SendNotifyMessageW(self.0, WM_ENDSESSION, 0, WITHOUT_SHUTDOWN) };
    }

    fn send(self, message: u32, w: usize) -> Option<usize> {
        const PATIENCE: u32 = 5000;
        let mut answer = 0;
        let done = unsafe {
            SendMessageTimeoutW(self.0, message, w, WITHOUT_SHUTDOWN, SMTO_ABORTIFHUNG, PATIENCE, &mut answer)
        };
        (done != 0).then_some(answer)
    }

    pub fn exists(self) -> bool {
        unsafe { IsWindow(self.0) != 0 }
    }

    pub fn class(self) -> String {
        let mut name = [0u16; 64];
        let length = unsafe { GetClassNameW(self.0, name.as_mut_ptr(), name.len() as i32) };
        String::from_utf16_lossy(&name[..length.max(0) as usize])
    }

    /// Kept from the screen by Windows, for example on another virtual desktop.
    fn is_cloaked(self) -> bool {
        let mut why = 0u32;
        unsafe { DwmGetWindowAttribute(self.0, DWMWA_CLOAKED as u32, (&raw mut why).cast(), 4) };
        why != 0
    }

    /// Many programs keep an empty window around only to get messages.
    fn has_size(self) -> bool {
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.0, &mut r) };
        r.right - r.left > 1 && r.bottom - r.top > 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_process_with_a_kind_of_window() {
        // Nearly every program with a window has one of these. Windows come and go meanwhile.
        let kind = "IME";
        let slowly = || all().into_iter().filter(|window| window.class() == kind).map(Window::process);
        let (before, found, after) = (slowly().collect::<HashSet<_>>(), processes_with(kind), slowly());
        assert!(after.filter(|process| before.contains(process)).all(|process| found.contains(&process)));
        assert!(processes_with("No window is called this").is_empty());
    }
}
