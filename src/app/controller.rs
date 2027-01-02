use super::files;
use super::message::{Message, Tell};
#[cfg(target_os = "linux")]
use super::placement::Area;
use super::placement::Spot;
use super::press::Press;
use super::sampler::{Sampler, Wanted};
use super::settings::Settings;
use super::stage::Stage;
use super::state::{Action, State, AWAY, FOLLOW};
use super::surface::Curves;
use crate::design_system::tokens::size;
#[cfg(target_os = "linux")]
use crate::design_system::Theme;
use crate::design_system::{Canvas, Side, Zoom};
use crate::features::programs::{Command, Programs};
use crate::features::tray::{Checked, Choice};
use crate::features::update::{Status, Updater};
use crate::features::{driver, startup};
use crate::platform::{process, Host};
use crate::widget::{self, button_at, Button, Reading, Snapshot, Style, View};
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::Duration;

/// Turns what the user does and what the sensors read into pictures on the stage.
pub struct Controller {
    tell: Tell,
    stage: Stage,
    sampler: Sampler,
    state: State,
    settings: Settings,
    settings_file: PathBuf,
    /// By a full-screen program, and the user does not want the widget on top of those.
    is_covered: bool,
    press: Option<Press>,
    /// The panel's top edge, kept in place while the user goes between pages.
    held_top: Option<i32>,
    /// The page has just jumped to the other screen edge, away from the mouse.
    has_jumped: bool,
    /// Asking Windows is slow, so this is only read when it can have changed.
    starts_with_windows: bool,
    driver_setup: Option<JoinHandle<std::io::Result<()>>>,
    updater: Updater,
    programs: Programs,
    /// The topmost visible one of the programs.
    first_row: usize,
    /// How far the wheel has turned since the programs moved by a whole row.
    wheel: i32,
}

impl Controller {
    pub fn new(host: Host, tell: Tell, sampler: Sampler, programs: Programs) -> Self {
        let settings_file = files::settings();
        let controller = Controller {
            tell,
            stage: Stage::new(host),
            sampler,
            state: State::default(),
            settings: Settings::load(&settings_file),
            settings_file,
            is_covered: false,
            press: None,
            held_top: None,
            has_jumped: false,
            starts_with_windows: false,
            driver_setup: None,
            updater: Updater::new(),
            programs,
            first_row: 0,
            wheel: 0,
        };
        controller.tell_sampler();
        controller
    }

    fn tell_sampler(&self) {
        let built_in_gpu = self.settings.shown.has(Reading::BuiltInGpu);
        self.sampler.want(Wanted { view: self.state.view, built_in_gpu, is_covered: self.is_covered });
    }

    pub fn view(&self) -> View {
        self.state.view
    }

    pub fn act(&mut self, action: Action) {
        let before = self.state;
        self.state = before.after(action);
        if self.state.view != before.view {
            self.tell_sampler();
            if View::Programs == before.view || View::Programs == self.state.view {
                self.first_row = 0;
                self.programs.tell(Command::Show(self.state.view == View::Programs));
            }
            if self.state.view == View::Settings {
                self.starts_with_windows = startup::is_enabled();
                self.updater.check_now_and_then(self.tell_later(Message::UpdateDone));
            }
            self.change_view(before.view);
        } else if self.state != before {
            self.redraw();
        }
    }

    /// New readings have arrived.
    pub fn refresh(&mut self) {
        let is_covered = !self.settings.over_full_screen && self.stage.is_covered();
        if is_covered != self.is_covered {
            self.is_covered = is_covered;
            self.tell_sampler();
            if !is_covered {
                // This reading still left out what nobody could see. The next one comes in a moment.
                return;
            }
        }
        if !is_covered {
            self.redraw();
        }
        self.stage.set_visible(!is_covered);
    }

    /// The list of programs has changed.
    pub fn programs_changed(&mut self) {
        if self.state.view == View::Programs {
            self.redraw();
        }
    }

    /// Windows is telling every program something and waits for each of them, also for those
    /// that are paused.
    #[cfg(windows)]
    pub fn windows_speaks(&self) {
        self.programs.tell(Command::Stir);
    }

    /// The PC is about to shut down, or not after all.
    #[cfg(windows)]
    pub fn shut_down(&self, is_shutting_down: bool) {
        self.programs.tell(Command::ShutDown(is_shutting_down));
    }

    /// The resolution, scaling or taskbar changed.
    pub fn screen_changed(&mut self) {
        self.stage.reset();
        self.held_top = None;
        self.redraw();
    }

    /// What a menu or a question needs to look like the panel, and to stay on its screen.
    #[cfg(target_os = "linux")]
    pub fn surroundings(&self) -> (Theme, f32, Area) {
        (self.settings.theme, self.stage.scale() * self.settings.zoom.factor(), self.stage.area())
    }

    fn spot(&self) -> Spot {
        Spot { side: self.settings.side, height: self.settings.height, top: self.held_top }
    }

    /// From design to screen pixels, for the page that is open now.
    /// What to draw. Whoever has said no is not asked with every look at the panel.
    fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.sampler.latest();
        snapshot.needs_power_permission &= !self.settings.driver_offered && self.settings.shown.has(Reading::Power);
        snapshot
    }

    fn scale(&self, snapshot: &Snapshot) -> f32 {
        let zoom = if self.state.view == View::Hidden { 1.0 } else { self.settings.zoom.factor() };
        let height = widget::height(self.state.view, snapshot, self.settings.shown);
        self.stage.area().fit(self.stage.scale() * zoom, height)
    }

    fn style(&self, snapshot: &Snapshot) -> Style {
        Style {
            side: self.settings.side,
            scale: self.scale(snapshot),
            pinned: self.state.pinned,
            theme: self.settings.theme,
            zoom: self.settings.zoom,
            shown: self.settings.shown,
            starts_with_windows: self.starts_with_windows,
            over_full_screen: self.settings.over_full_screen,
            installing: self.driver_setup.is_some(),
            update: self.updater.status(),
            first_row: self.first_row,
        }
    }

    fn draw(&mut self) -> bool {
        let snapshot = self.snapshot();
        let style = self.style(&snapshot);
        let picture = widget::render(self.state.view, &snapshot, &self.programs.list(), style);
        let hidden = self.state.view == View::Hidden;
        let curves = if hidden { Curves::default() } else { Curves::of_panel(style.scale) };
        self.stage.load(&picture, curves, hidden)
    }

    /// Touches the screen only if the picture changed.
    fn redraw(&mut self) {
        if self.draw() {
            self.stage.show(self.spot());
        }
    }

    fn change_view(&mut self, previous: View) {
        let before = self.stage.width();
        if previous.is_page() && self.state.view.is_page() {
            self.held_top = Some(self.stage.edges(self.spot()).0);
            self.draw();
            self.stage.show(self.spot());
        } else if self.state.view == View::Hidden {
            self.stage.slide(self.spot(), before, (size::STRIP_WIDTH * self.stage.scale()).round() as i32);
            self.held_top = None;
            self.draw();
            self.stage.show(self.spot());
            Canvas::forget_letters();
            process::trim_memory();
        } else {
            self.draw();
            self.stage.slide(self.spot(), before, self.stage.width());
        }
    }

    /// `y` is that of the mouse on the screen, as it is in `drag`.
    pub fn press(&mut self, y: i32) {
        let (top, bottom) = self.stage.edges(self.spot());
        // A held page is not centred on the saved height, so drag from where it is.
        let height = match self.held_top {
            Some(_) => self.stage.area().height_at((top + bottom) / 2),
            None => self.settings.height,
        };
        self.press = Some(Press::new(y, height));
    }

    /// Dragging moves the widget along the edge. Returns whether the button is held.
    pub fn drag(&mut self, y: i32) -> bool {
        let Some(press) = &mut self.press else { return false };
        if let Some(height) = press.drag_to(y, self.stage.area()) {
            self.settings.height = height;
            self.held_top = None;
            self.stage.show(self.spot());
        }
        true
    }

    /// `x` and `y` are in screen pixels from the corner of the widget.
    pub fn release(&mut self, x: i32, y: i32) -> std::io::Result<()> {
        let Some(press) = self.press.take() else { return Ok(()) };
        if press.was_click() {
            let snapshot = self.snapshot();
            let style = self.style(&snapshot);
            let (x_design, y_design) = (x as f32 / style.scale, y as f32 / style.scale);
            self.click(button_at(self.state.view, &snapshot, &self.programs.list(), style, x_design, y_design), y)
        } else {
            self.save_settings();
            Ok(())
        }
    }

    fn click(&mut self, button: Option<Button>, y: i32) -> std::io::Result<()> {
        match button {
            Some(Button::GetMissing) => {
                #[cfg(windows)]
                self.install_driver();
                #[cfg(target_os = "linux")]
                self.ask_for_power();
                return Ok(());
            }
            Some(Button::Restart) => {
                self.restart();
                return Ok(());
            }
            Some(Button::Uninstall) => {
                // Not in the middle of installing something.
                if self.driver_setup.is_none() && !matches!(self.updater.status(), Status::Installing(_)) {
                    (self.tell)(Message::Uninstall);
                }
                return Ok(());
            }
            Some(Button::CheckForUpdates) => {
                self.updater.check(self.tell_later(Message::UpdateDone));
                self.redraw();
                return Ok(());
            }
            Some(Button::Update) => {
                self.updater.install(self.tell_later(Message::UpdateDone));
                self.redraw();
                return Ok(());
            }
            Some(Button::StartWithWindows) => return self.switch_startup(),
            Some(Button::OverFullScreen) => {
                self.switch_over_full_screen();
                return Ok(());
            }
            Some(Button::Side(side)) => {
                if side != self.settings.side {
                    self.move_to(side);
                    self.has_jumped = true;
                }
                return Ok(());
            }
            Some(Button::Wish(row, wish)) => {
                self.tell_about(row, |key| Command::Pick(key, wish));
                return Ok(());
            }
            Some(Button::End(row)) => {
                self.tell_about(row, Command::End);
                return Ok(());
            }
            Some(Button::Undo(row)) => {
                self.tell_about(row, Command::Undo);
                return Ok(());
            }
            Some(Button::WakeAll) => {
                self.programs.tell(Command::KeepAll);
                return Ok(());
            }
            Some(Button::Scroll(rows)) => {
                self.scroll(rows);
                return Ok(());
            }
            Some(Button::Theme(theme)) => self.settings.theme = theme,
            Some(Button::Zoom(zoom)) => self.resize(zoom, y),
            Some(Button::Reading(reading)) => {
                self.settings.shown = self.settings.shown.toggled(reading);
                self.tell_sampler();
                // Whoever has said no before gets another chance this way.
                #[cfg(target_os = "linux")]
                if reading == Reading::Power && self.settings.shown.has(reading) {
                    self.ask_for_power();
                }
            }
            other => {
                self.act(Action::Clicked(other));
                return Ok(());
            }
        }
        self.redraw();
        self.save_settings();
        Ok(())
    }

    /// The list only grows at its end, so the row is still the one that was drawn.
    fn tell_about(&self, row: usize, command: impl FnOnce(String) -> Command) {
        if let Some(row) = self.programs.list().rows.into_iter().nth(row) {
            self.programs.tell(command(row.key));
        }
    }

    fn scroll(&mut self, rows: isize) {
        if self.state.view == View::Programs {
            let snapshot = self.snapshot();
            self.first_row = widget::scroll(&snapshot, &self.programs.list(), self.style(&snapshot), rows);
            self.redraw();
        }
    }

    /// `turned` is positive for up, and in units of which a notch has 120.
    pub fn wheel(&mut self, turned: i32) {
        const NOTCH: i32 = 120;
        self.wheel += turned;
        let rows = self.wheel / NOTCH;
        self.wheel %= NOTCH;
        self.scroll(-rows as isize);
    }

    /// Keeps what is at `y`, in screen pixels from the top of the widget, where it is. The
    /// user can then try the sizes without following the buttons.
    fn resize(&mut self, zoom: Zoom, y: i32) {
        let snapshot = self.snapshot();
        let (top, _) = self.stage.edges(self.spot());
        let before = self.scale(&snapshot);
        self.settings.zoom = zoom;
        let y_after = y as f32 * self.scale(&snapshot) / before;
        self.held_top = Some(top + y - y_after.round() as i32);
    }

    /// True once, on a PC without the driver.
    #[cfg(windows)]
    pub fn should_offer_driver(&mut self) -> bool {
        if self.settings.driver_offered || !driver::is_possible() || driver::is_installed() {
            return false;
        }
        self.settings.driver_offered = true;
        self.save_settings();
        true
    }

    /// Opens the widget at its very first start. Nobody would look for a thin strip.
    #[cfg(target_os = "linux")]
    pub fn introduce(&mut self) {
        if !self.settings_file.exists() {
            self.save_settings();
            self.act(Action::AskedToOpen);
        }
    }

    #[cfg(target_os = "linux")]
    fn ask_for_power(&self) {
        if self.driver_setup.is_none() && driver::is_possible() && !driver::is_installed() {
            (self.tell)(Message::AskForPower);
        }
    }

    /// The user does not want to see the power of the CPU.
    #[cfg(target_os = "linux")]
    pub fn leave_power_hidden(&mut self) {
        self.settings.driver_offered = true;
        self.save_settings();
        self.redraw();
    }

    pub fn install_driver(&mut self) {
        if self.driver_setup.is_some() {
            return;
        }
        self.driver_setup = Some(driver::install(self.tell_later(Message::DriverDone)));
        self.redraw();
    }

    /// The sensors notice a new driver by themselves.
    pub fn driver_done(&mut self) -> std::io::Result<()> {
        let result = self.driver_setup.take().map_or(Ok(()), |setup| {
            setup.join().unwrap_or_else(|_| Err(std::io::Error::other("The installation stopped unexpectedly.")))
        });
        self.redraw();
        result
    }

    /// For work on another thread, to say that it is done.
    fn tell_later(&self, message: Message) -> impl FnOnce() + Send + 'static {
        let tell = self.tell.clone();
        move || tell(message)
    }

    /// A check or an installation has ended. A new version starts right away.
    pub fn update_done(&mut self) -> std::io::Result<()> {
        let result = self.updater.finish();
        self.redraw();
        if result? {
            self.restart();
        }
        Ok(())
    }

    /// Shows what Windows says afterwards, since the change can fail.
    fn switch_startup(&mut self) -> std::io::Result<()> {
        let result = if startup::is_enabled() { startup::disable() } else { startup::enable() };
        self.starts_with_windows = startup::is_enabled();
        self.redraw();
        result
    }

    pub fn checked(&self) -> Checked {
        Checked {
            open: self.state.view.is_page(),
            left_edge: self.settings.side == Side::Left,
            over_full_screen: self.settings.over_full_screen,
            start_with_windows: startup::is_enabled(),
        }
    }

    /// Everything in the menu except quitting, which belongs to the window.
    pub fn choose(&mut self, choice: Choice) -> std::io::Result<()> {
        match choice {
            Choice::ShowOrHide => self.act(Action::Toggled),
            Choice::Programs => self.act(Action::AskedForPrograms),
            Choice::Settings => self.act(Action::AskedForSettings),
            Choice::LeftEdge => {
                self.move_to(if self.settings.side == Side::Left { Side::Right } else { Side::Left });
            }
            Choice::OverFullScreen => self.switch_over_full_screen(),
            Choice::StartWithWindows => return self.switch_startup(),
            Choice::Restart => self.restart(),
            Choice::Quit => {}
        }
        Ok(())
    }

    /// Closing the window belongs to the window, and must wait until this is free.
    fn restart(&self) {
        (self.tell)(Message::Restart);
    }

    /// How long the widget waits for a mouse that has just left it.
    pub fn patience(&mut self) -> Duration {
        if std::mem::take(&mut self.has_jumped) {
            FOLLOW
        } else {
            AWAY
        }
    }

    fn switch_over_full_screen(&mut self) {
        self.settings.over_full_screen ^= true;
        self.refresh();
        self.save_settings();
    }

    fn move_to(&mut self, side: Side) {
        self.settings.side = side;
        self.draw();
        self.stage.show(self.spot());
        self.save_settings();
    }

    /// Losing a setting is not worth interrupting anyone for.
    fn save_settings(&self) {
        let _ = self.settings.save(&self.settings_file);
    }
}
