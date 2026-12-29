//! Building blocks shared by the features. They take plain values, never sensors.

mod block;
mod control;
mod gauge;
mod graph;
mod meter;

pub use block::{background, heading, value_with_note};
pub use control::{on_push_button, push_button, segment_at, segments, switch, Pick, Push};
pub use gauge::{Gauge, Stat};
pub use graph::Sample;
pub use meter::{fraction, meter, meter_up, stacked, ticks, Part};
