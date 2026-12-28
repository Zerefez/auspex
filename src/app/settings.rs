use crate::design_system::{Side, Theme, Zoom};
use crate::widget::{Reading, Shown};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub side: Side,
    /// From 0 (top of the screen) to 1 (bottom).
    pub height: f32,
    pub over_full_screen: bool,
    pub theme: Theme,
    pub zoom: Zoom,
    pub shown: Shown,
    /// Whether the user has been asked to install the driver. Asked only once.
    pub driver_offered: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            side: Side::Right,
            height: 0.5,
            over_full_screen: false,
            theme: Theme::default(),
            zoom: Zoom::default(),
            shown: Shown::default(),
            driver_offered: false,
        }
    }
}

impl Settings {
    /// Anything missing or unreadable keeps its default.
    pub fn load(file: &Path) -> Self {
        std::fs::read_to_string(file).map(|text| Self::parse(&text)).unwrap_or_default()
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(file, self.to_text())
    }

    fn parse(text: &str) -> Self {
        let mut s = Settings::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            match (key.trim(), value.trim()) {
                ("side", "left") => s.side = Side::Left,
                ("side", "right") => s.side = Side::Right,
                ("height", v) => s.height = v.parse().ok().filter(|h| (0.0..=1.0).contains(h)).unwrap_or(s.height),
                ("over_full_screen", v) => s.over_full_screen = v == "true",
                ("driver_offered", v) => s.driver_offered = v == "true",
                ("theme", v) => s.theme = named(&Theme::ALL, Theme::name, v).unwrap_or(s.theme),
                ("size", v) => s.zoom = named(&Zoom::ALL, Zoom::name, v).unwrap_or(s.zoom),
                ("hide", v) => {
                    let names = v.split(',').filter_map(|name| named(&Reading::ALL, Reading::name, name.trim()));
                    s.shown = names.fold(s.shown, |shown, r| if shown.has(r) { shown.toggled(r) } else { shown });
                }
                ("show", v) => {
                    let names = v.split(',').filter_map(|name| named(&Reading::ALL, Reading::name, name.trim()));
                    s.shown = names.fold(s.shown, |shown, r| if shown.has(r) { shown } else { shown.toggled(r) });
                }
                _ => {}
            }
        }
        s
    }

    fn to_text(&self) -> String {
        let side = if self.side == Side::Left { "left" } else { "right" };
        // Only what differs from the default, so a later version can add readings.
        let changed = |to: bool| {
            let readings = Reading::ALL.into_iter().filter(|r| self.shown.has(*r) == to && r.by_default() != to);
            readings.map(Reading::name).collect::<Vec<_>>().join(", ")
        };
        format!(
            "side = {side}\nheight = {}\nover_full_screen = {}\ntheme = {}\nsize = {}\nhide = {}\nshow = {}\ndriver_offered = {}\n",
            self.height,
            self.over_full_screen,
            self.theme.name(),
            self.zoom.name(),
            changed(false),
            changed(true),
            self.driver_offered
        )
    }
}

fn named<T: Copy>(all: &[T], name: fn(T) -> &'static str, text: &str) -> Option<T> {
    all.iter().copied().find(|item| name(*item) == text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_round_trip() {
        let shown = Shown::default().toggled(Reading::Fans).toggled(Reading::Memory).toggled(Reading::BuiltInGpu);
        let s = Settings {
            side: Side::Left,
            height: 0.25,
            over_full_screen: true,
            theme: Theme::Light,
            zoom: Zoom::Large,
            shown,
            driver_offered: true,
        };
        assert_eq!(Settings::parse(&s.to_text()), s);
    }

    #[test]
    fn ignores_nonsense() {
        assert_eq!(Settings::parse("height = 7\nside = up\nhello"), Settings::default());
        assert_eq!(Settings::parse("height = NaN"), Settings::default());
        assert_eq!(Settings::parse("theme = pink\nsize = huge\nhide = Disk, , cpu"), Settings::default());
    }

    #[test]
    fn a_file_from_before_themes_still_loads() {
        let s = Settings::parse("side = left\nheight = 0.25\nover_full_screen = false\n");
        assert_eq!(s, Settings { side: Side::Left, height: 0.25, ..Default::default() });
    }

    #[test]
    fn something_always_stays_visible() {
        let s = Settings::parse("hide = CPU, GPU, Fans, RAM, Power");
        assert!(Reading::ALL.into_iter().any(|r| s.shown.has(r)));
        let twice = Settings::parse("hide = CPU, CPU");
        assert!(!twice.shown.has(Reading::Cpu));
    }
}
