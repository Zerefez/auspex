//! The widget's window on X11, which on Wayland runs through XWayland. Wayland itself lets no
//! program choose its place on the screen.

mod popup;
mod uninstall;

use super::controller::Controller;
use super::files;
use super::message::{Message, Tell};
use super::sampler::Sampler;
use super::state::{Action, AWAY, HOVER};
use crate::features::programs::Programs;
use crate::features::startup;
use crate::features::tray::{self, Choice, TrayIcon};
use crate::features::update::own_program;
use crate::platform::pause;
use crate::platform::process::{self, OnlyCopy};
use crate::platform::{Display, Host, Input};
use crate::widget::{Popup, View};
use popup::{Open, Purpose};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

const NAME: &str = "zervitor";

const SETTING_FAILED: &str = "Could not change this setting.";
const UPDATE_FAILED: &str = "Could not update Zervitor.";
const POWER_FAILED: &str = "Could not allow reading the CPU power.";
const RESTART_FAILED: &str = "Could not start Zervitor again.";
const UNINSTALL_FAILED: &str = "Could not uninstall Zervitor completely.";

/// The numbers that X gives the buttons of the mouse. Turning the wheel presses two of them.
mod button {
    pub const LEFT: u8 = 1;
    pub const RIGHT: u8 = 3;
    pub const WHEEL_UP: u8 = 4;
    pub const WHEEL_DOWN: u8 = 5;
}

/// How far a step of the wheel counts for the controller.
const WHEEL_STEP: i32 = 120;

/// How long the mouse is gone before the menu closes. On Wayland nobody tells of a click on
/// another program's window, so this is the other way to get rid of it.
const MENU_AWAY: Duration = Duration::from_millis(1500);

/// What reaches the window.
enum Event {
    Input(Input),
    Message(Message),
    /// The user does something with the icon by the clock.
    Tray(tray::Event),
    /// The user started Zervitor while it was running.
    AskedToOpen,
    /// The desktop has ended.
    ScreenGone,
}

/// Runs the widget until it is closed. A second copy opens the first one instead, and one that
/// Zervitor has started as a guard only looks after the paused programs.
pub fn run() {
    if std::env::args().nth(1).as_deref() == Some(pause::GUARD) {
        return pause::guard();
    }
    if let Err(why) = try_run() {
        eprintln!("Zervitor: {why}");
        std::process::exit(1);
    }
}

fn try_run() -> Result<(), String> {
    let only_copy = match OnlyCopy::claim(NAME) {
        Ok(Some(only_copy)) => only_copy,
        Ok(None) => return Ok(()),
        Err(why) => return Err(format!("could not see whether it runs already: {why}")),
    };
    // A program from a package is in the menu already, and one under development should not be.
    if let Some(program) = own_program().filter(|_| !cfg!(debug_assertions)) {
        if let Err(why) = startup::add_to_menu(&program) {
            eprintln!("Zervitor: could not add it to the menu: {why}");
        }
    }
    let display = Arc::new(Display::open()?);
    let host = Host::open(&display)?;
    let (sender, inbox) = channel();

    let to_window = sender.clone();
    only_copy.listen(move || drop(to_window.send(Event::AskedToOpen)));
    let to_window = sender.clone();
    let tell: Tell = Arc::new(move |message| drop(to_window.send(Event::Message(message))));
    let to_window = sender.clone();
    let on_tray = move |event| drop(to_window.send(Event::Tray(event)));
    let screen = display.clone();
    std::thread::spawn(move || {
        while let Some(input) = screen.next() {
            let _ = sender.send(Event::Input(input));
        }
        let _ = sender.send(Event::ScreenGone);
    });

    let (on_reading, on_programs) = (tell.clone(), tell.clone());
    let sampler = Sampler::start(move || on_reading(Message::Reading));
    let programs = Programs::start(files::programs(), move || on_programs(Message::Programs));
    let window = host.window();
    let controller = Controller::new(host, tell, sampler, programs);
    let app = App {
        window,
        // Some desktops don't talk over this bus, or show no icons. The widget is there all the same.
        tray: TrayIcon::new(&controller.checked(), on_tray).ok(),
        controller,
        display,
        popup: None,
        is_mouse_inside: false,
        hover_ends: None,
        away_ends: None,
    };
    app.run(&inbox);
    Ok(())
}

struct App {
    display: Arc<Display>,
    controller: Controller,
    window: u32,
    tray: Option<TrayIcon>,
    /// The menu or a question. There is only one at a time.
    popup: Option<Open>,
    is_mouse_inside: bool,
    /// When the mouse has rested on the strip for long enough.
    hover_ends: Option<Instant>,
    /// When the mouse has been gone for long enough, from the widget or the menu.
    away_ends: Option<Instant>,
}

/// Whether the program goes on.
#[derive(PartialEq)]
enum Next {
    GoOn,
    Quit,
}

impl App {
    fn run(mut self, inbox: &Receiver<Event>) {
        self.controller.introduce();
        if std::env::args().nth(1).as_deref() == Some(startup::OPEN) {
            self.controller.act(Action::AskedToOpen);
        }
        loop {
            let next_timer = self.hover_ends.into_iter().chain(self.away_ends).min();
            let event = match next_timer {
                Some(at) => inbox.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            // Reading the sensors and moving the mouse change nothing in the menu.
            let is_frequent = matches!(event, Ok(Event::Message(Message::Reading) | Event::Input(Input::Moved(_))));
            let next = match event {
                Ok(Event::Input(input)) => self.input(input),
                Ok(Event::Message(message)) => self.message(message),
                Ok(Event::Tray(event)) => self.tray_event(event),
                Ok(Event::AskedToOpen) => {
                    self.controller.act(Action::AskedToOpen);
                    Next::GoOn
                }
                Err(RecvTimeoutError::Timeout) => Next::GoOn,
                Ok(Event::ScreenGone) | Err(RecvTimeoutError::Disconnected) => Next::Quit,
            };
            if next == Next::Quit {
                return;
            }
            self.look_at_timers(Instant::now());
            if let Some(tray) = self.tray.as_ref().filter(|_| !is_frequent) {
                tray.update(&self.controller.checked());
            }
        }
    }

    fn tray_event(&mut self, event: tray::Event) -> Next {
        match event {
            tray::Event::Clicked => self.controller.act(Action::Toggled),
            tray::Event::AskedForMenu(at) => self.open_menu(at),
            tray::Event::Chosen(choice) => return self.choose(choice),
            // The ticks are looked at after every event.
            tray::Event::MenuOpens => {}
        }
        Next::GoOn
    }

    fn look_at_timers(&mut self, now: Instant) {
        if self.hover_ends.is_some_and(|at| at <= now) {
            self.hover_ends = None;
            self.controller.act(Action::Hovered);
        }
        if self.away_ends.is_some_and(|at| at <= now) {
            self.away_ends = None;
            // The widget goes together with the menu. On Wayland, it can look as if the mouse was
            // back once the menu is gone.
            self.popup = self.popup.take().filter(|popup| !popup.is_menu());
            self.controller.act(Action::MovedAway);
        }
    }

    fn message(&mut self, message: Message) -> Next {
        match message {
            Message::Reading => self.controller.refresh(),
            Message::Programs => self.controller.programs_changed(),
            Message::AskForPower => self.ask_for_power(),
            Message::DriverDone => {
                let result = self.controller.driver_done();
                self.report(POWER_FAILED, result);
            }
            Message::UpdateDone => {
                let result = self.controller.update_done();
                self.report(UPDATE_FAILED, result);
            }
            Message::Restart => {
                let why = process::start_again();
                self.report(RESTART_FAILED, Err(why));
            }
            Message::Uninstall => {
                let question = Popup::question("Uninstall Zervitor?", &uninstall::question(), &["Uninstall", "Cancel"]);
                self.open_popup(question, Purpose::Uninstall, None);
            }
        }
        Next::GoOn
    }

    fn input(&mut self, input: Input) -> Next {
        match input {
            Input::ScreenChanged => self.controller.screen_changed(),
            Input::Restacked => {
                self.display.raise(self.window);
                self.popup.iter().for_each(|popup| self.display.raise(popup.window()));
            }
            Input::Entered(window) | Input::Left(window) if self.is_of_popup(window) => {
                let is_gone = input == Input::Left(window) && self.popup.as_ref().is_some_and(Open::is_menu);
                self.away_ends = is_gone.then(|| Instant::now() + MENU_AWAY);
            }
            Input::Entered(window) if window == self.window => self.mouse_entered(),
            Input::Left(window) if window == self.window => self.mouse_left(),
            // An open menu also gets what happens beside it.
            Input::Moved(mouse) | Input::Pressed(mouse, _) | Input::Released(mouse, _) if self.popup.is_some() => {
                let choice = self.choice_at(mouse.window, mouse.x, mouse.y);
                return self.in_popup(input, choice);
            }
            Input::Moved(mouse) => drop(self.controller.drag(mouse.screen.1)),
            Input::Pressed(mouse, button::LEFT) => self.controller.press(mouse.screen.1),
            Input::Pressed(_, button::WHEEL_UP) => self.controller.wheel(WHEEL_STEP),
            Input::Pressed(_, button::WHEEL_DOWN) => self.controller.wheel(-WHEEL_STEP),
            Input::Released(mouse, button::LEFT) => {
                let result = self.controller.release(mouse.x, mouse.y);
                self.report(SETTING_FAILED, result);
            }
            Input::Released(mouse, button::RIGHT) => self.open_menu(mouse.screen),
            _ => {}
        }
        Next::GoOn
    }

    fn mouse_entered(&mut self) {
        self.is_mouse_inside = true;
        self.away_ends = None;
        if self.controller.view() == View::Hidden && self.popup.is_none() {
            self.hover_ends = Some(Instant::now() + HOVER);
        }
    }

    fn mouse_left(&mut self) {
        self.is_mouse_inside = false;
        self.hover_ends = None;
        self.away_ends = match &self.popup {
            None => Some(Instant::now() + self.controller.patience()),
            Some(popup) => popup.is_menu().then(|| Instant::now() + MENU_AWAY),
        };
    }

    fn is_of_popup(&self, window: u32) -> bool {
        self.popup.as_ref().is_some_and(|popup| popup.window() == window)
    }

    fn choice_at(&self, window: u32, x: i32, y: i32) -> Option<usize> {
        self.popup.as_ref().filter(|popup| popup.window() == window)?.choice_at(x, y)
    }

    fn in_popup(&mut self, input: Input, choice: Option<usize>) -> Next {
        let Some(popup) = &mut self.popup else { return Next::GoOn };
        match (input, choice) {
            (Input::Moved(_), choice) => popup.mark(choice),
            (Input::Pressed(..), None) if popup.is_menu() => self.close_popup(),
            (Input::Released(_, button::LEFT | button::RIGHT), Some(choice)) => return self.picked(choice),
            _ => {}
        }
        Next::GoOn
    }

    fn picked(&mut self, choice: usize) -> Next {
        let Some(popup) = self.popup.take() else { return Next::GoOn };
        self.popup_closed();
        match &popup.purpose {
            Purpose::Menu(choices) => return self.choose(choices[choice]),
            Purpose::Uninstall if choice == 0 => match uninstall::run() {
                Ok(()) => return Next::Quit,
                result => self.report(UNINSTALL_FAILED, result),
            },
            Purpose::AllowPower if choice == 0 => self.controller.install_driver(),
            Purpose::AllowPower => self.controller.leave_power_hidden(),
            Purpose::Uninstall | Purpose::Notice => {}
        }
        Next::GoOn
    }

    fn choose(&mut self, choice: Choice) -> Next {
        if choice == Choice::Quit {
            return Next::Quit;
        }
        // The mouse left the widget for the menu, which must not close what is about to open.
        if matches!(choice, Choice::ShowOrHide | Choice::Programs | Choice::Settings) {
            self.away_ends = None;
        }
        let result = self.controller.choose(choice);
        self.report(SETTING_FAILED, result);
        Next::GoOn
    }

    /// Opening something that Linux has closed for a reason needs a clear yes.
    fn ask_for_power(&mut self) {
        const WHY: &str = "Linux hides it, since a harmful program could use it to guess at passwords and keys. \
                           If you allow it, every program that you start can read it, not only Zervitor.\n\n\
                           Linux then asks for your password once, for the program /bin/sh.";
        let question = Popup::question("Show the power of your CPU?", WHY, &["Allow", "No"]);
        self.open_popup(question, Purpose::AllowPower, None);
    }

    fn open_menu(&mut self, at: (i32, i32)) {
        let items = tray::items(&self.controller.checked());
        let menu = Popup::menu(items.iter().map(|(_, text, is_ticked)| (*text, *is_ticked)));
        let choices = items.iter().map(|(choice, ..)| *choice).collect();
        self.open_popup(menu, Purpose::Menu(choices), Some(at));
    }

    fn report(&mut self, failed: &str, result: std::io::Result<()>) {
        if let Err(why) = result {
            self.open_popup(Popup::question(failed, &why.to_string(), &["OK"]), Purpose::Notice, None);
        }
    }

    fn open_popup(&mut self, popup: Popup, purpose: Purpose, at: Option<(i32, i32)>) {
        self.popup = None;
        (self.hover_ends, self.away_ends) = (None, None);
        match Open::new(&self.display, popup, purpose, self.controller.surroundings(), at) {
            Ok(open) => self.popup = Some(open),
            Err(why) => eprintln!("Zervitor: {why}"),
        }
    }

    fn close_popup(&mut self) {
        self.popup = None;
        self.popup_closed();
    }

    /// The widget hides again, unless the mouse is on it.
    fn popup_closed(&mut self) {
        self.away_ends = (!self.is_mouse_inside).then(|| Instant::now() + AWAY);
    }
}
