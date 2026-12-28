use super::tokens::{color, Color};

/// How serious a reading is. Colour appears only through this.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tone {
    #[default]
    Cool,
    Warm,
    Hot,
}

/// The colours of one block.
pub struct Palette {
    pub fill: Color,
    pub ink: Color,
    pub muted: Color,
    pub number: Color,
    pub mark: Color,
    pub track: Color,
}

impl Tone {
    pub fn color(self) -> Color {
        match self {
            Tone::Cool => color::COOL,
            Tone::Warm => color::WARM,
            Tone::Hot => color::HOT,
        }
    }

    /// A hot block is filled with its colour, so everything on it turns dark.
    pub fn palette(self) -> Palette {
        if self == Tone::Hot {
            let ink = color::SURFACE;
            return Palette { fill: color::HOT, ink, muted: ink, number: ink, mark: ink, track: color::HOT_TRACK };
        }
        Palette {
            fill: color::SURFACE,
            ink: color::INK,
            muted: color::MUTED,
            number: if self == Tone::Warm { color::WARM } else { color::INK },
            mark: self.color(),
            track: color::TRACK,
        }
    }
}
