use super::controller::Controller;
use super::message::{Message, Tell};
use super::sampler::Sampler;
use super::state::{self, Action};
use super::{files, takeover, uninstall};
use crate::features::cpu;
use crate::features::programs::Programs;
use crate::features::tray::{self, Choice, TrayIcon};
use crate::features::update;
use crate::platform::{process, screen, wide, Host, Machine};
use crate::widget::View;
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::System::DataExchange::WM_DDE_INITIATE;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const NAME: &str = "zervitor";

const READING: u32 = WM_APP + 1;
const TRAY: u32 = WM_APP + 2;
const ASKED_TO_OPEN: u32 = WM_APP + 3;
const DRIVER_DONE: u32 = WM_APP + 4;
const RESTART: u32 = WM_APP + 5;
const UPDATE_DONE: u32 = WM_APP + 6;
const PROGRAMS: u32 = WM_APP + 7;
const UNINSTALL: u32 = WM_APP + 8;

fn number(message: Message) -> u32 {
    match message {
        Message::Reading => READING,
        Message::Programs => PROGRAMS,
        Message::DriverDone => DRIVER_DONE,
        Message::UpdateDone => UPDATE_DONE,
        Message::Restart => RESTART,
        Message::Uninstall => UNINSTALL,
    }
}

/// What Windows and some programs tell everyone, one after the other. Each has to answer.
const TOLD_TO_ALL: [u32; 10] = [
    WM_SETTINGCHANGE,
    WM_DISPLAYCHANGE,
    WM_POWERBROADCAST,
    WM_THEMECHANGED,
    WM_SYSCOLORCHANGE,
    WM_DWMCOLORIZATIONCOLORCHANGED,
    WM_FONTCHANGE,
    WM_TIMECHANGE,
    WM_DEVICECHANGE,
    // An old way of handing over a file to open, which still asks every window.
    WM_DDE_INITIATE,
];

const SETTING_FAILED: &str = "Could not change this setting.";
const RESTART_FAILED: &str = "Could not start Zervitor again.";
const UNINSTALL_FAILED: &str = "Could not uninstall Zervitor completely.";
const DRIVER_FAILED: &str = "Could not finish installing PawnIO. You can also get it from https://pawnio.eu.";

const TAKEOVER_FAILED: &str = "Could not take over from Auspex, the earlier name of Zervitor.";
const START_NOT_TAKEN: &str = "Zervitor does not start with Windows yet. You can turn that on in its settings.";

const UPDATE_FAILED: &str = "Could not update Zervitor.";

/// The number of each timer, and its time in milliseconds.
const HOVER: (usize, u32) = (1, state::HOVER.as_millis() as u32);
const AWAY: (usize, u32) = (2, state::AWAY.as_millis() as u32);

const WM_MOUSELEAVE: u32 = 0x02A3;

struct App {
    controller: Controller,
    tray: TrayIcon,
    mouse_inside: bool,
    taskbar_created: u32,
    /// What to do once the window has closed.
    next: Option<Next>,
}

#[derive(Clone, Copy, PartialEq)]
enum Next {
    Restart,
    Uninstall,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Windows can call back while a message is being handled. Such a nested message gets
/// `None` here and the standard treatment.
fn with_app<T>(work: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|app| app.try_borrow_mut().ok()?.as_mut().map(work))
}

/// A 64-bit Windows shows a 32-bit program other folders and settings than the real ones, so
/// Zervitor could not keep a program closed there.
fn suits_windows() -> bool {
    let windows = Machine::of_windows();
    let suits = Machine::OF_PROGRAM != Machine::X86 || windows == Machine::X86;
    if !suits {
        let text = format!(
            "This Zervitor is for 32-bit Windows, and yours has 64 bits.\n\n\
             Please get {} from https://github.com/Zerefez/zervitor/releases/latest instead.",
            update::file_for(windows)
        );
        unsafe { MessageBoxW(null_mut(), wide(&text).as_ptr(), wide("Zervitor").as_ptr(), MB_ICONINFORMATION) };
    }
    suits
}

/// Runs the widget until it is closed. A second copy opens the first one instead.
pub fn run() {
    if uninstall::is_asked_for() {
        return remove();
    }
    if !suits_windows() {
        return;
    }
    let Some(only_copy) = process::claim_name(NAME) else {
        unsafe { PostMessageW(FindWindowW(wide(NAME).as_ptr(), null()), ASKED_TO_OPEN, 0, 0) };
        return;
    };
    if let Err(why) = takeover::take_files() {
        // Going on would begin with empty settings, and forget the programs that were closed.
        return report(null_mut(), TAKEOVER_FAILED, Some(Err(why)));
    }
    report(null_mut(), START_NOT_TAKEN, Some(takeover::take_start()));
    update::tidy_up();
    process::take_usual_priority();
    process::hear_of_shutdown_first();
    let window = create();
    let address = window as isize;
    let tell: Tell = Arc::new(move |message| {
        unsafe { PostMessageW(address as HWND, number(message), 0, 0) };
    });
    let (on_reading, on_programs) = (tell.clone(), tell.clone());
    let sampler = Sampler::start(move || on_reading(Message::Reading));
    let programs = Programs::start(files::programs(), move || on_programs(Message::Programs));
    let app = App {
        controller: Controller::new(Host::new(window), tell, sampler, programs),
        tray: TrayIcon::new(window, TRAY, "Zervitor"),
        mouse_inside: false,
        taskbar_created: listen_to_others(window),
        next: None,
    };
    APP.with(|slot| *slot.borrow_mut() = Some(app));

    offer_driver(window);

    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        unsafe { DispatchMessageW(&message) };
    }
    let app = APP.with(|slot| slot.borrow_mut().take());
    match app.and_then(|app| app.next) {
        Some(Next::Restart) => {
            // The next copy closes at once if the name is still taken.
            drop(only_copy);
            report(null_mut(), RESTART_FAILED, Some(process::start_again(&[])));
        }
        // That one waits until this has ended.
        Some(Next::Uninstall) => {
            report(null_mut(), UNINSTALL_FAILED, Some(process::start_again(&[uninstall::ARGUMENT])));
        }
        None => {}
    }
}

/// Whoever started this learns from the exit code whether it worked.
fn remove() {
    let result = uninstall::run(|text| {
        let style = MB_ICONINFORMATION | MB_SETFOREGROUND;
        unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Zervitor").as_ptr(), style) };
    });
    let failed = result.is_err();
    report(null_mut(), UNINSTALL_FAILED, Some(result));
    if failed {
        std::process::exit(1);
    }
}

/// The button is easy to hit by mistake, so "No" is the usual answer.
fn wants_to_uninstall(window: HWND) -> bool {
    let question = "Uninstall Zervitor?\n\n\
                    This also removes its settings. Programs that you closed will start with Windows again.";
    let style = MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_SETFOREGROUND;
    unsafe { MessageBoxW(window, wide(question).as_ptr(), wide("Zervitor").as_ptr(), style) == IDYES }
}

/// Ends the widget. What comes next has to wait until then.
fn end(window: HWND, next: Next) {
    with_app(|app| app.next = Some(next));
    unsafe { DestroyWindow(window) };
}

/// The first start on a PC without PawnIO. Installing a driver needs a clear yes.
fn offer_driver(window: HWND) {
    if with_app(|app| app.controller.should_offer_driver()) != Some(true) {
        return;
    }
    let readings =
        if cpu::is_supported() { "CPU temperature, power, clock and fan speeds" } else { "motherboard fan speeds" };
    let question = format!(
        "To show {readings}, Zervitor needs PawnIO, a free driver from https://pawnio.eu.\n\n\
         Download (3 MB) and install it now?"
    );
    let style = MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND;
    if unsafe { MessageBoxW(window, wide(&question).as_ptr(), wide("Zervitor").as_ptr(), style) } == IDYES {
        with_app(|app| app.controller.install_driver());
    }
}

fn create() -> HWND {
    let name = wide(NAME);
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(handle),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&class);
        let style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        CreateWindowExW(
            style,
            name.as_ptr(),
            name.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    }
}

/// The taskbar and most programs run with fewer rights, so their messages have to be let
/// through. Returns the one that tells of a new taskbar.
fn listen_to_others(window: HWND) -> u32 {
    let taskbar_created = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    for message in [taskbar_created, TRAY].into_iter().chain(TOLD_TO_ALL) {
        unsafe { ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, null_mut()) };
    }
    taskbar_created
}

unsafe extern "system" fn handle(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        WM_RBUTTONUP => open_menu(window),
        TRAY if l as u32 == WM_RBUTTONUP => open_menu(window),
        WM_LBUTTONUP => {
            let result = with_app(|app| app.controller.release(l as i16 as i32, (l >> 16) as i16 as i32));
            ReleaseCapture();
            report(window, SETTING_FAILED, result);
            return 0;
        }
        RESTART => {
            end(window, Next::Restart);
            return 0;
        }
        UNINSTALL => {
            if wants_to_uninstall(window) {
                end(window, Next::Uninstall);
            }
            return 0;
        }
        DRIVER_DONE => {
            report(window, DRIVER_FAILED, with_app(|app| app.controller.driver_done()));
            return 0;
        }
        UPDATE_DONE => {
            report(window, UPDATE_FAILED, with_app(|app| app.controller.update_done()));
            return 0;
        }
        _ => {}
    }
    match with_app(|app| app.handle(window, message, w, l)) {
        Some(true) => 0,
        _ => DefWindowProcW(window, message, w, l),
    }
}

/// The menu handles messages of its own while it is open, so the app must be free.
fn open_menu(window: HWND) {
    let Some(checked) = with_app(|app| app.controller.checked()) else { return };
    match tray::show(window, checked) {
        Some(Choice::Quit) => {
            unsafe { DestroyWindow(window) };
        }
        Some(choice) => {
            // The mouse left the widget for the menu, which must not close what was just opened.
            if matches!(choice, Choice::ShowOrHide | Choice::Programs | Choice::Settings) {
                unsafe { KillTimer(window, AWAY.0) };
            }
            report(window, SETTING_FAILED, with_app(|app| app.controller.choose(choice)));
        }
        None => {}
    }
}

/// The message box also handles messages of its own, so the app must be free here too.
fn report(window: HWND, failed: &str, result: Option<std::io::Result<()>>) {
    if let Some(Err(why)) = result {
        let text = wide(&format!("{failed}\n\n{why}"));
        unsafe { MessageBoxW(window, text.as_ptr(), wide("Zervitor").as_ptr(), MB_ICONWARNING) };
    }
}

impl App {
    /// Returns whether the message is dealt with.
    fn handle(&mut self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> bool {
        if TOLD_TO_ALL.contains(&message) {
            self.controller.windows_speaks();
        }
        match message {
            READING => self.controller.refresh(),
            PROGRAMS => self.controller.programs_changed(),
            ASKED_TO_OPEN => self.controller.act(Action::AskedToOpen),
            TRAY if l as u32 == WM_LBUTTONUP => self.controller.act(Action::Toggled),
            WM_MOUSEMOVE => self.mouse_moved(window),
            WM_MOUSELEAVE => self.mouse_left(window),
            WM_TIMER => self.timer(window, w),
            WM_LBUTTONDOWN => {
                unsafe { SetCapture(window) };
                self.controller.press(screen::cursor().y);
            }
            WM_MOUSEWHEEL => self.controller.wheel((w >> 16) as i16 as i32),
            WM_DISPLAYCHANGE | WM_DPICHANGED => self.controller.screen_changed(),
            WM_SETTINGCHANGE if w as u32 == SPI_SETWORKAREA => self.controller.screen_changed(),
            WM_QUERYENDSESSION => {
                self.controller.shut_down(true);
                return false;
            }
            WM_ENDSESSION if w == 0 => self.controller.shut_down(false),
            other if other == self.taskbar_created => self.tray.show(),
            _ => return false,
        }
        true
    }

    fn mouse_moved(&mut self, window: HWND) {
        if self.controller.drag(screen::cursor().y) || self.mouse_inside {
            return;
        }
        self.mouse_inside = true;
        let mut watch = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: window,
            dwHoverTime: 0,
        };
        unsafe {
            TrackMouseEvent(&mut watch);
            KillTimer(window, AWAY.0);
            if self.controller.view() == View::Hidden {
                SetTimer(window, HOVER.0, HOVER.1, None);
            }
        }
    }

    fn mouse_left(&mut self, window: HWND) {
        self.mouse_inside = false;
        unsafe {
            KillTimer(window, HOVER.0);
            SetTimer(window, AWAY.0, self.controller.patience().as_millis() as u32, None);
        }
    }

    fn timer(&mut self, window: HWND, id: usize) {
        unsafe { KillTimer(window, id) };
        let inside = is_over(window, screen::cursor());
        if id == HOVER.0 && inside && !screen::mouse_is_down() {
            self.controller.act(Action::Hovered);
        }
        if id == AWAY.0 && !inside {
            self.controller.act(Action::MovedAway);
        } else if id == AWAY.0 && !self.mouse_inside {
            // It rests on a clear part next to the curves. Windows won't say when it leaves.
            unsafe { SetTimer(window, AWAY.0, AWAY.1, None) };
        }
    }
}

fn is_over(window: HWND, point: POINT) -> bool {
    let mut r = RECT::default();
    unsafe { GetWindowRect(window, &mut r) };
    (r.left..r.right).contains(&point.x) && (r.top..r.bottom).contains(&point.y)
}
