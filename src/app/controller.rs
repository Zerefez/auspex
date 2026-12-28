use super::press::Press;
use super::sampler::Sampler;
use super::settings::Settings;
use super::stage::{Spot, Stage};
use super::state::{Action, State};
use crate::design_system::Side;
use crate::features::startup;
use crate::features::tray::{Checked, Choice};
use crate::platform::{paths, process, screen};
use crate::widget::{self, button_at, Style, View};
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
}

impl Controller {
    pub fn new(window: HWND, sampler: Sampler) -> Self {
        let settings_file = paths::local_app_data().unwrap_or_default().join("edge-monitor").join("settings.txt");
        Controller {
            stage: Stage::new(window),
            sampler,
            state: State::default(),
            settings: Settings::load(&settings_file),
            settings_file,
            press: None,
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
            self.change_view();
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
        self.redraw();
    }

    fn spot(&self) -> Spot {
        Spot { side: self.settings.side, height: self.settings.height }
    }

    fn draw(&mut self) -> bool {
        let style = Style { side: self.settings.side, scale: self.stage.scale(), pinned: self.state.pinned };
        let picture = widget::render(self.state.view, &self.sampler.latest(), style);
        self.stage.load(&picture, self.state.view == View::Hidden)
    }

    /// Touches the screen only if the picture changed.
    fn redraw(&mut self) {
        if self.draw() {
            self.stage.show(self.spot());
        }
    }

    fn change_view(&mut self) {
        let before = self.stage.width();
        if self.state.view == View::Hidden {
            self.stage.slide(self.spot(), before, 1);
            self.draw();
            self.stage.show(self.spot());
            process::trim_memory();
        } else {
            self.draw();
            self.stage.slide(self.spot(), before, self.stage.width());
        }
    }

    pub fn press(&mut self) {
        self.press = Some(Press::new(screen::cursor().y, self.settings.height));
    }

    /// Dragging moves the widget along the edge. Returns whether the button is held.
    pub fn drag(&mut self) -> bool {
        let Some(press) = &mut self.press else { return false };
        if let Some(height) = press.drag_to(screen::cursor().y, self.stage.area()) {
            self.settings.height = height;
            self.stage.show(self.spot());
        }
        true
    }

    /// `x` and `y` are in screen pixels from the corner of the widget.
    pub fn release(&mut self, x: i32, y: i32) {
        let Some(press) = self.press.take() else { return };
        if press.was_click() {
            let to_design = |v: i32| v as f32 / self.stage.scale();
            self.act(Action::Clicked(button_at(to_design(x), to_design(y))));
        } else {
            self.save_settings();
        }
    }

    pub fn checked(&self) -> Checked {
        Checked {
            open: self.state.view == View::Open,
            left_edge: self.settings.side == Side::Left,
            over_full_screen: self.settings.over_full_screen,
            start_with_windows: startup::is_enabled(),
        }
    }

    /// Everything in the menu except quitting, which belongs to the window.
    pub fn choose(&mut self, choice: Choice) -> std::io::Result<()> {
        match choice {
            Choice::ShowOrHide => self.act(Action::Toggled),
            Choice::LeftEdge => self.switch_side(),
            Choice::OverFullScreen => {
                self.settings.over_full_screen ^= true;
                self.refresh();
                self.save_settings();
            }
            Choice::StartWithWindows if startup::is_enabled() => startup::disable()?,
            Choice::StartWithWindows => startup::enable()?,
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
