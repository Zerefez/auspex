use super::amd::{AmdDriver, AmdReading};
use super::card::{Card, Maker};
use super::nvidia::{full_power, NvidiaDriver};
use super::GpuReading;

/// One graphics card of any maker. Windows knows most of it, and the maker's driver
/// adds the rest.
pub struct GpuSensor {
    card: Card,
    driver: Driver,
    load: Option<f64>,
}

enum Driver {
    Nvidia { full_watts: Option<f64>, driver: Option<NvidiaDriver> },
    Amd(AmdDriver),
    None,
}

impl GpuSensor {
    pub fn open() -> Option<Self> {
        Card::main().map(GpuSensor::new)
    }

    /// Every card in the PC, to check them on hardware that is not at hand.
    pub fn all() -> Vec<Self> {
        Card::all().into_iter().map(GpuSensor::new).collect()
    }

    fn new(mut card: Card) -> Self {
        let driver = match card.maker {
            Maker::Nvidia => {
                let share = card.read(false).and_then(|vitals| vitals.power_share).unwrap_or_default();
                Driver::Nvidia { full_watts: full_power(card.slot, share), driver: NvidiaDriver::open(card.slot) }
            }
            Maker::Amd => AmdDriver::open(card.slot, card.built_in).map_or(Driver::None, Driver::Amd),
            Maker::Intel | Maker::Other => Driver::None,
        };
        GpuSensor { card, driver, load: None }
    }

    /// Everything except the history and tone, which need earlier readings. Without
    /// `with_load`, the last load stays. `None` means that the card is gone and has to
    /// be opened again.
    pub fn read(&mut self, with_load: bool) -> Option<GpuReading> {
        let (mut full_watts, mut amd) = (None, AmdReading::default());
        let mut load = None;
        match &self.driver {
            Driver::Nvidia { full_watts: full, driver } => {
                full_watts = *full;
                load = driver.as_ref().filter(|_| with_load).and_then(NvidiaDriver::load);
            }
            Driver::Amd(driver) => {
                amd = driver.read();
                load = amd.load;
            }
            Driver::None => {}
        }
        let vitals = self.card.read(with_load && load.is_none())?;
        if with_load {
            self.load = load.or(vitals.load);
        }
        let fan_share = vitals.fan_rpm.zip(vitals.max_fan_rpm).map(|(now, most)| 100.0 * now / most);
        Some(GpuReading {
            name: self.card.name.clone(),
            built_in: self.card.built_in,
            celsius: vitals.celsius,
            load: self.load,
            watts: amd.watts.or(vitals.power_share.zip(full_watts).map(|(share, full)| share * full)),
            max_watts: full_watts,
            memory_gib: vitals.memory_gib,
            fan_rpm: amd.fan_rpm.or(vitals.fan_rpm),
            fan_percent: amd.fan_percent.or(fan_share),
            ..Default::default()
        })
    }
}
