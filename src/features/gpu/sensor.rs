use super::amd::{AmdDriver, AmdReading};
use super::card::{Card, Kind, Maker, GIB};
use super::nvidia::{full_power, NvidiaDriver};
use super::GpuReading;
use std::time::{Duration, Instant};

/// Whether to ask a card for its load, which is far more work than the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    No,
    /// Not if the card says by its power that nothing has changed.
    IfChanged,
    Yes,
}

/// One graphics card of any maker. Windows knows most of it, and the maker's driver
/// adds the rest.
pub struct GpuSensor {
    card: Card,
    driver: Driver,
    load: Option<f64>,
    /// When the driver last told the load, and the power at that time as a part of the limit.
    load_from: Option<(Instant, f64)>,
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

    fn new(card: Card) -> Self {
        let driver = match card.maker {
            Maker::Nvidia => {
                let share = card.read().and_then(|vitals| vitals.power_share).unwrap_or_default();
                Driver::Nvidia { full_watts: full_power(card.slot, share), driver: NvidiaDriver::open(card.slot) }
            }
            Maker::Amd => AmdDriver::open(card.slot, card.built_in).map_or(Driver::None, Driver::Amd),
            Maker::Intel | Maker::Other => Driver::None,
        };
        let amd = AmdReading::default();
        GpuSensor { card, driver, load: None, load_from: None, megahertz: None, amd }
    }

    /// Everything except the history and tone, which need earlier readings. The last load and
    /// clock stay if they are not asked for.
    /// `None` means that the card is gone and has to be opened again.
    pub fn read(&mut self, load: Ask, with_clock: bool) -> Option<GpuReading> {
        let vitals = self.card.read()?;
        let now = Instant::now();
        let is_asked = match load {
            Ask::No => false,
            Ask::IfChanged => !self.is_load_the_same(now, vitals.power_share),
            Ask::Yes => true,
        };
        if is_asked {
            let load = self.ask_driver();
            self.load_from = load.and(vitals.power_share).map(|share| (now, share));
            self.load = load.or_else(|| self.card.load());
        }
        if with_clock {
            self.megahertz = self.card.megahertz();
        }
        let full_watts = match self.driver {
            Driver::Nvidia { full_watts, .. } => full_watts,
            Driver::Amd(_) | Driver::None => None,
        };
        let fan_share = vitals.fan_rpm.zip(self.card.max_fan_rpm).map(|(now, most)| 100.0 * now / most);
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

    fn ask_driver(&mut self) -> Option<f64> {
        match &self.driver {
            Driver::Nvidia { driver, .. } => driver.as_ref().and_then(NvidiaDriver::load),
            Driver::Amd(driver) => {
                self.amd = driver.read();
                self.amd.load
            }
            Driver::None => None,
        }
    }

    /// Only known for NVIDIA, whose power is always up to date. AMD's comes with the load. What
    /// the card itself says is an average since the last time, which the power does not vouch for.
    fn is_load_the_same(&self, now: Instant, power_share: Option<f64>) -> bool {
        matches!(self.driver, Driver::Nvidia { .. }) && draws_the_same(self.load_from, now, power_share)
    }
}

/// Whether a card draws about as much power as a short while ago.
fn draws_the_same(before: Option<(Instant, f64)>, now: Instant, share: Option<f64>) -> bool {
    const SHORT: Duration = Duration::from_secs(30);
    const ABOUT: f64 = 0.01;
    before
        .zip(share)
        .is_some_and(|((then, before), share)| now.duration_since(then) < SHORT && (share - before).abs() < ABOUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steady_card_is_only_asked_now_and_then() {
        let then = Instant::now();
        let after = |seconds| then + Duration::from_secs(seconds);
        let before = Some((then, 0.16));
        assert!(draws_the_same(before, after(6), Some(0.165)));
        assert!(!draws_the_same(before, after(6), Some(0.18)), "it does more now");
        assert!(!draws_the_same(before, after(6), Some(0.14)), "it does less now");
        assert!(!draws_the_same(before, after(30), Some(0.16)), "the load can change without the power");
        assert!(!draws_the_same(before, after(6), None), "nothing is known");
        assert!(!draws_the_same(None, after(6), Some(0.16)), "it was never asked");
    }
}
