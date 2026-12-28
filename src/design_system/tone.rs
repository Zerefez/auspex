use super::tokens::{Color, Colors};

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
    pub fn color(self, colors: &Colors) -> Color {
        match self {
            Tone::Cool => colors.cool,
            Tone::Warm => colors.warm,
            Tone::Hot => colors.hot,
        }
    }

    /// A hot block is filled with its colour, so everything on it turns dark.
    pub fn palette(self, colors: &Colors) -> Palette {
        if self == Tone::Hot {
            let ink = colors.on_hot;
            return Palette { fill: colors.hot, ink, muted: ink, number: ink, mark: ink, track: colors.hot_track };
        }
        Palette {
            fill: colors.surface,
            ink: colors.ink,
            muted: colors.muted,
            number: if self == Tone::Warm { colors.warm } else { colors.ink },
            mark: self.color(colors),
            track: colors.track,
        }
    }
}
