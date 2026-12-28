use super::format::number;
use crate::design_system::components::fraction;
use crate::design_system::Tone;

/// A feature's short form, for the hidden strip and the peek rail.
pub struct Cell {
    pub label: &'static str,
    pub value: String,
    pub unit: &'static str,
    /// From 0 to 1.
    pub fill: f32,
    pub tone: Tone,
}

impl Cell {
    /// Temperature as the number, load as the bar.
    pub fn chip(label: &'static str, celsius: Option<f64>, load: Option<f64>, tone: Tone) -> Self {
        Cell { label, value: number(celsius, 0, "°"), unit: "", fill: fraction(load, 100.0), tone }
    }
}

/// Picks the message for a tone; a cool reading has nothing to say.
pub fn alert_for(tone: Tone, warm: &'static str, hot: &'static str) -> Option<&'static str> {
    match tone {
        Tone::Cool => None,
        Tone::Warm => Some(warm),
        Tone::Hot => Some(hot),
    }
}
