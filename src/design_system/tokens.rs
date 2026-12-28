//! Every colour, size and text style. Change the look here and nowhere else.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8);

/// The colours of one theme.
#[derive(Debug, PartialEq)]
pub struct Colors {
    pub surface: Color,
    pub ink: Color,
    pub muted: Color,
    pub second: Color,
    /// Text on something that can't be used now.
    pub faint: Color,
    pub line: Color,
    pub track: Color,
    pub cool: Color,
    pub warm: Color,
    pub hot: Color,
    pub hot_track: Color,
    /// Text and marks on a block filled with `hot`.
    pub on_hot: Color,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl Theme {
    pub const ALL: [Theme; 2] = [Theme::Dark, Theme::Light];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Dark => "Dark",
            Theme::Light => "Light",
        }
    }

    pub fn colors(self) -> &'static Colors {
        match self {
            Theme::Dark => &DARK,
            Theme::Light => &LIGHT,
        }
    }
}

const DARK: Colors = Colors {
    surface: Color(0x0b, 0x0b, 0x0c),
    ink: Color(0xff, 0xff, 0xff),
    muted: Color(0xa0, 0xa0, 0xa6),
    second: Color(0x96, 0x96, 0x9c),
    faint: Color(0x5e, 0x5e, 0x66),
    line: Color(0x26, 0x26, 0x2a),
    track: Color(0x2c, 0x2c, 0x31),
    cool: Color(0x1f, 0xe0, 0xd0),
    warm: Color(0xff, 0x9a, 0x1f),
    hot: Color(0xff, 0x33, 0x54),
    hot_track: Color(0xc2, 0x29, 0x42),
    on_hot: Color(0x0b, 0x0b, 0x0c),
};

/// Teal and orange are darker here, or they would fade into the white.
const LIGHT: Colors = Colors {
    surface: Color(0xfb, 0xfb, 0xfc),
    ink: Color(0x0b, 0x0b, 0x0c),
    muted: Color(0x62, 0x62, 0x6a),
    second: Color(0x8a, 0x8a, 0x92),
    faint: Color(0xb0, 0xb0, 0xb8),
    line: Color(0xe4, 0xe4, 0xe8),
    track: Color(0xdc, 0xdc, 0xe1),
    cool: Color(0x00, 0x8f, 0x84),
    warm: Color(0xb8, 0x5c, 0x00),
    hot: Color(0xff, 0x33, 0x54),
    hot_track: Color(0xc2, 0x29, 0x42),
    on_hot: Color(0x0b, 0x0b, 0x0c),
};

/// The icon's polished metal, from top to bottom: sky, a dark horizon, light ground.
pub const CHROME: [(f32, Color); 5] = [
    (0.0, Color(0xff, 0xff, 0xff)),
    (0.45, Color(0xc8, 0xc8, 0xce)),
    (0.52, Color(0x78, 0x78, 0x80)),
    (0.6, Color(0xb0, 0xb0, 0xb8)),
    (1.0, Color(0xf4, 0xf4, 0xf8)),
];

/// How big everything but the strip is drawn. The sizes below are before this.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Zoom {
    Small,
    #[default]
    Medium,
    Large,
}

impl Zoom {
    pub const ALL: [Zoom; 3] = [Zoom::Small, Zoom::Medium, Zoom::Large];

    pub fn name(self) -> &'static str {
        match self {
            Zoom::Small => "Small",
            Zoom::Medium => "Medium",
            Zoom::Large => "Large",
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            Zoom::Small => 0.7,
            Zoom::Medium => 0.8,
            Zoom::Large => 0.9,
        }
    }
}

pub mod size {
    pub const STRIP_WIDTH: f32 = 3.0;
    pub const STRIP_WIDTH_HOT: f32 = 5.0;
    pub const STRIP_BAR: f32 = 18.0;
    pub const STRIP_GAP: f32 = 2.0;
    pub const RAIL_WIDTH: f32 = 88.0;
    pub const RAIL_CELL: f32 = 84.0;
    pub const RAIL_MARGIN: f32 = 14.0;
    pub const PANEL_WIDTH: f32 = 340.0;
    pub const PANEL_HEADER: f32 = 56.0;
    pub const MARGIN: f32 = 20.0;
    pub const CONTENT: f32 = PANEL_WIDTH - 2.0 * MARGIN;
    pub const RADIUS: f32 = 22.0;
    /// How far the panel curves outward where it meets the screen edge, like a notch.
    pub const FLARE: f32 = 22.0;
    pub const BUTTON: f32 = 44.0;
    pub const METER: f32 = 3.0;
    pub const HAIRLINE: f32 = 1.0;
    /// Width and height of one of several choices.
    pub const SEGMENT: (f32, f32) = (68.0, 28.0);
    pub const SMALL_SEGMENT: (f32, f32) = (50.0, 24.0);
}

#[derive(Clone, Copy)]
pub enum Weight {
    Regular,
    Medium,
    Bold,
}

/// `tracking` is letter spacing as a part of the size.
#[derive(Clone, Copy)]
pub struct TextStyle {
    pub weight: Weight,
    pub size: f32,
    pub tracking: f32,
}

pub mod text {
    use super::{TextStyle, Weight};

    const fn style(weight: Weight, size: f32, tracking: f32) -> TextStyle {
        TextStyle { weight, size, tracking }
    }

    pub const TITLE: TextStyle = style(Weight::Bold, 15.0, 0.0);
    pub const BODY: TextStyle = style(Weight::Regular, 14.0, 0.0);
    pub const CAPTION: TextStyle = style(Weight::Regular, 13.0, 0.0);
    pub const DISPLAY: TextStyle = style(Weight::Medium, 60.0, -0.05);
    pub const VALUE_LARGE: TextStyle = style(Weight::Medium, 24.0, -0.03);
    pub const VALUE: TextStyle = style(Weight::Medium, 22.0, -0.02);
    pub const VALUE_SMALL: TextStyle = style(Weight::Medium, 16.0, 0.0);
    pub const UNIT: TextStyle = style(Weight::Medium, 15.0, 0.0);
}
