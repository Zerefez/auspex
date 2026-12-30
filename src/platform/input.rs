//! The mouse and the keyboard.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// When `delay` last touched the keyboard and the mouse, and when the user had done so before.
/// Both in milliseconds since Windows started, in one number, so that they always belong
/// together.
static OWN: AtomicU64 = AtomicU64::new(0);

/// How long nobody has touched the mouse or the keyboard.
pub fn idle_time() -> Duration {
    let last = last_use();
    // Not any earlier, or a touch in between would lie in the future.
    let now = unsafe { GetTickCount() };
    Duration::from_millis(last.map_or(0, |last| now.wrapping_sub(last).into()))
}

fn last_use() -> Option<u32> {
    Some(by_user(last_input()?, OWN.load(Ordering::Relaxed)))
}

/// To Windows it is all the same who it was.
fn last_input() -> Option<u32> {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    (unsafe { GetLastInputInfo(&mut last) } != 0).then_some(last.dwTime)
}

fn by_user(last: u32, own: u64) -> u32 {
    if last == (own >> 32) as u32 {
        own as u32
    } else {
        last
    }
}

/// Where on the screen the mouse points.
pub fn pointer() -> (i32, i32) {
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

/// How long Windows takes to pass on a key and a move of the mouse. Some programs ask to see
/// all of them first, and Windows waits for each such program that is paused.
///
/// The key does not exist on any keyboard, and the pointer goes one step out and back. A move
/// of no length would not be shown to anyone.
pub fn delay() -> Duration {
    const NO_KEY: VIRTUAL_KEY = 0xE8;
    let key = KEYBDINPUT { wVk: NO_KEY, dwFlags: KEYEVENTF_KEYUP, ..Default::default() };
    let step = |dx| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dwFlags: MOUSEEVENTF_MOVE, ..Default::default() } },
    };
    let all = [INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: key } }, step(1), step(-1)];
    let used = last_use();
    let start = Instant::now();
    unsafe { SendInput(all.len() as u32, all.as_ptr(), size_of::<INPUT>() as i32) };
    let delay = start.elapsed();
    if let (Some(used), Some(own)) = (used, last_input()) {
        OWN.store(u64::from(own) << 32 | u64::from(used), Ordering::Relaxed);
    }
    delay
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_zervitor_does_is_not_the_user() {
        let own = 5000 << 32 | 1000;
        assert_eq!(by_user(5000, own), 1000, "nobody has done anything since");
        assert_eq!(by_user(5016, own), 5016, "the user is back");
        assert_eq!(by_user(1000, 0), 1000, "Zervitor has not done anything yet");
    }
}
