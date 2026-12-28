use crate::design_system::Side;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub side: Side,
    /// From 0 (top of the screen) to 1 (bottom).
    pub height: f32,
    pub over_full_screen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { side: Side::Right, height: 0.5, over_full_screen: false }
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
                _ => {}
            }
        }
        s
    }

    fn to_text(&self) -> String {
        let side = if self.side == Side::Left { "left" } else { "right" };
        format!("side = {side}\nheight = {}\nover_full_screen = {}\n", self.height, self.over_full_screen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_round_trip() {
        let s = Settings { side: Side::Left, height: 0.25, over_full_screen: true };
        assert_eq!(Settings::parse(&s.to_text()), s);
    }

    #[test]
    fn ignores_nonsense() {
        assert_eq!(Settings::parse("height = 7\nside = up\nhello"), Settings::default());
        assert_eq!(Settings::parse("height = NaN"), Settings::default());
    }
}
