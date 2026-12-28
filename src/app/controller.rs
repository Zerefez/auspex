use super::placement::Spot;
use super::press::Press;
use super::sampler::Sampler;
use super::settings::Settings;
use super::stage::Stage;
use super::state::{Action, State};
use crate::design_system::Side;
use crate::features::startup;
use crate::features::tray::{Checked, Choice};
use crate::platform::{paths, process, screen};
use crate::widget::{self, button_at, Button, Style, View};
use std::path::PathBuf;
use windows_sys::Win32::Foundation::HWND;

/// Turns what the user does and what the sensors read into pictures on the stage.
pub struct Controller {
    stage: Stage,
    sampler: Sampler,
    state: State,
    settings: Settings,
    settings_file: PathBuf,
    press: Option<Press>,
    /// The panel's top edge, kept in place while the user goes between pages.
    held_top: Option<i32>,
    /// Asking Windows is slow, so this is only read when it can have changed.
    starts_with_windows: bool,
}

impl Controller {
    pub fn new(window: HWND, sampler: Sampler) -> Self {
        let settings_file = paths::local_app_data().unwrap_or_default().join("auspex").join("settings.txt");
        Controller {
            stage: Stage::new(window),
            sampler,
            state: State::default(),
            settings: Settings::load(&settings_file),
            settings_file,
            press: None,
            held_top: None,
            starts_with_windows: false,
        }
    }

    pub fn view(&self) -> View {
        self.state.view
    }

    pub fn act(&mut self, action: Action) {
        let before = self.state;
        self.state = before.after(action);
        if self.state.view != before.view {
            self.sampler.show(self.state.view);
            if self.state.view == View::Settings {
                self.starts_with_windows = startup::is_enabled();
            }
            self.change_view(before.view);
        } else if self.state != before {
            self.redraw();
        }
    }

    /// New readings have arrived.
    pub fn refresh(&mut self) {
        let visible = self.settings.over_full_screen || !self.stage.is_covered();
        if visible {
            self.redraw();
        }
        self.stage.set_visible(visible);
    }

    /// The resolution, scaling or taskbar changed.
    pub fn screen_changed(&mut self) {
        self.stage.reset();
        self.held_top = None;
        self.redraw();
    }

    fn spot(&self) -> Spot {
        Spot { side: self.settings.side, height: self.settings.height, top: self.held_top }
    }

    fn draw(&mut self) -> bool {
        let style = Style {
            side: self.settings.side,
            scale: self.stage.scale(),
            pinned: self.state.pinned,
            theme: self.settings.theme,
            shown: self.settings.shown,
            starts_with_windows: self.starts_with_windows,
        };
        let picture = widget::render(self.state.view, &self.sampler.latest(), style);
        self.stage.load(&picture, self.state.view == View::Hidden)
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
            self.stage.slide(self.spot(), before, 1);
            self.held_top = None;
            self.draw();
            self.stage.show(self.spot());
            process::trim_memory();
        } else {
            self.draw();
            self.stage.slide(self.spot(), before, self.stage.width());
        }
    }

    pub fn press(&mut self) {
        let (top, bottom) = self.stage.edges(self.spot());
        // A held page is not centred on the saved height, so drag from where it is.
        let height = match self.held_top {
            Some(_) => self.stage.area().height_at((top + bottom) / 2),
            None => self.settings.height,
        };
        self.press = Some(Press::new(screen::cursor().y, height));
    }

    /// Dragging moves the widget along the edge. Returns whether the button is held.
    pub fn drag(&mut self) -> bool {
        let Some(press) = &mut self.press else { return false };
        if let Some(height) = press.drag_to(screen::cursor().y, self.stage.area()) {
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
            let to_design = |v: i32| v as f32 / self.stage.scale();
            self.click(button_at(self.state.view, to_design(x), to_design(y)))
        } else {
            self.save_settings();
            Ok(())
        }
    }

    fn click(&mut self, button: Option<Button>) -> std::io::Result<()> {
        match button {
            Some(Button::StartWithWindows) => return self.switch_startup(),
            Some(Button::Theme(theme)) => self.settings.theme = theme,
            Some(Button::Reading(reading)) => self.settings.shown = self.settings.shown.toggled(reading),
            other => {
                self.act(Action::Clicked(other));
                return Ok(());
            }
        }
        self.redraw();
        self.save_settings();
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
            Choice::Settings => self.act(Action::AskedForSettings),
            Choice::LeftEdge => self.switch_side(),
            Choice::OverFullScreen => {
                self.settings.over_full_screen ^= true;
                self.refresh();
                self.save_settings();
            }
            Choice::StartWithWindows => return self.switch_startup(),
            Choice::Quit => {}
        }
        Ok(())
    }

    fn switch_side(&mut self) {
        self.settings.side = if self.settings.side == Side::Left { Side::Right } else { Side::Left };
        self.draw();
        self.stage.show(self.spot());
        self.save_settings();
    }

    /// Losing a setting is not worth interrupting anyone for.
    fn save_settings(&self) {
        let _ = self.settings.save(&self.settings_file);
    }
}
