#[cfg(windows)]
mod asus;
mod board;
#[cfg(windows)]
mod counters;
#[cfg(windows)]
mod detect;
#[cfg(windows)]
mod laptop;
#[cfg(windows)]
mod lenovo;
mod section;
#[cfg_attr(target_os = "linux", path = "sensor_linux.rs")]
mod sensor;

#[cfg(windows)]
pub use laptop::LaptopFans;
pub use section::Fans;
#[cfg(windows)]
pub use sensor::FanChip;
pub use sensor::FanMonitor;

/// Fans connected to the motherboard, in rpm. In some laptops it knows those of the GPU too.
#[derive(Clone, Default, PartialEq)]
pub struct BoardFans {
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    pub pump: Option<f64>,
    pub middle: Option<f64>,
    pub most_rpm: Option<f64>,
    pub in_laptop: bool,
}
