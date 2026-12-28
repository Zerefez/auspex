use super::amd::{AmdDriver, AmdReading};
use super::card::{Card, Kind, Maker, GIB};
use super::nvidia::{full_power, NvidiaDriver};
use super::GpuReading;

/// One graphics card of any maker. Windows knows most of it, and the maker's driver
/// adds the rest.
pub struct GpuSensor {
    card: Card,
    driver: Driver,
    load: Option<f64>,
    megahertz: Option<f64>,
    amd: AmdReading,
}

enum Driver {
    Nvidia { full_watts: Option<f64>, driver: Option<NvidiaDriver> },
    Amd(AmdDriver),
    None,
}

impl GpuSensor {
    pub fn open(kind: Kind) -> Option<Self> {
        Card::find(kind).map(GpuSensor::new)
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
        GpuSensor { card, driver, load: None, megahertz: None, amd: AmdReading::default() }
    }

    /// Everything except the history and tone, which need earlier readings. Without
    /// `with_load`, the last load stays, and so does the rest that is slow to ask for. The
    /// same goes for the clock.
    /// `None` means that the card is gone and has to be opened again.
    pub fn read(&mut self, with_load: bool, with_clock: bool) -> Option<GpuReading> {
        let mut full_watts = None;
        let mut load = None;
        match &self.driver {
            Driver::Nvidia { full_watts: full, driver } => {
                full_watts = *full;
                load = driver.as_ref().filter(|_| with_load).and_then(NvidiaDriver::load);
            }
            Driver::Amd(driver) if with_load => {
                self.amd = driver.read();
                load = self.amd.load;
            }
            Driver::Amd(_) | Driver::None => {}
        }
        let vitals = self.card.read(with_load && load.is_none())?;
        if with_load {
            self.load = load.or(vitals.load);
        }
        if with_clock {
            self.megahertz = self.card.megahertz();
        }
        let fan_share = vitals.fan_rpm.zip(vitals.max_fan_rpm).map(|(now, most)| 100.0 * now / most);
        Some(GpuReading {
            name: self.card.name.clone(),
            built_in: self.card.built_in,
            celsius: vitals.celsius,
            load: self.load,
            watts: self.amd.watts.or(vitals.power_share.zip(full_watts).map(|(share, full)| share * full)),
            max_watts: full_watts,
            megahertz: self.megahertz,
            memory_gib: vitals.memory_gib,
            memory_total_gib: Some(self.card.memory as f64 / GIB).filter(|gib| *gib > 0.0),
            fan_rpm: self.amd.fan_rpm.or(vitals.fan_rpm),
            fan_percent: self.amd.fan_percent.or(fan_share),
            ..Default::default()
        })
    }
}
