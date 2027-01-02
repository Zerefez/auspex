use super::amd::{AmdDriver, AmdReading};
use super::card::{Card, Vitals};
use super::nvidia::{full_power, NvidiaDriver};
use super::nvml::Nvml;
use super::{Ask, GpuReading, Kind, Maker, GIB};
use std::time::{Duration, Instant};

/// One graphics card of any maker. Windows knows most of it, and the maker's driver
/// adds the rest.
pub struct GpuSensor {
    card: Card,
    driver: Option<Driver>,
    rest: Rest,
    sleep: Sleep,
    memory_gib: Option<f64>,
    vitals: Vitals,
    load: Option<f64>,
    /// When the driver last told the load, and the power at that time as a part of the limit.
    load_from: Option<(Instant, f64)>,
    megahertz: Option<f64>,
    amd: AmdReading,
    nvidia: NvidiaReading,
}

enum Driver {
    Nvidia { driver: Option<NvidiaDriver>, library: Option<Nvml> },
    Amd(AmdDriver),
    None,
}

impl Driver {
    fn open(card: &Card) -> Self {
        match card.maker {
            Maker::Nvidia => {
                let driver = (!card.can_sleep).then(|| NvidiaDriver::open(card.slot)).flatten();
                Driver::Nvidia { driver, library: None }
            }
            Maker::Amd => AmdDriver::open(card.slot, card.built_in).map_or(Driver::None, Driver::Amd),
            Maker::Intel | Maker::Other => Driver::None,
        }
    }
}

#[derive(Default)]
struct NvidiaReading {
    full_watts: Option<f64>,
    told_by_windows: bool,
    celsius: Option<f64>,
    watts: Option<f64>,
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
        GpuSensor {
            card,
            driver: None,
            rest: Rest::default(),
            sleep: Sleep::default(),
            memory_gib: None,
            vitals: Vitals::default(),
            load: None,
            load_from: None,
            megahertz: None,
            amd: AmdReading::default(),
            nvidia: NvidiaReading::default(),
        }
    }

    /// Everything except the history and tone, which need earlier readings. The last load and
    /// clock stay if they are not asked for.
    /// `None` means that the card is gone and has to be opened again.
    pub fn read(&mut self, load: Ask, with_clock: bool) -> Option<GpuReading> {
        self.memory_gib = Some(self.card.memory_gib()?);
        let now = Instant::now();
        let is_asleep = self.card.is_asleep();
        let seems_asleep = self.sleep.follow(is_asleep, now);
        if is_asleep || seems_asleep {
            self.let_go(load);
            return Some(if seems_asleep { self.asleep() } else { self.awake() });
        }
        self.vitals = self.card.vitals();
        let is_asked = match load {
            Ask::No => false,
            Ask::IfChanged => !self.is_load_the_same(now, self.vitals.power_share),
            Ask::Yes => true,
        };
        if is_asked {
            self.ask(now, self.vitals.power_share);
        }
        if with_clock {
            self.megahertz = self.card.megahertz();
        }
        Some(self.awake())
    }

    fn awake(&self) -> GpuReading {
        let vitals = &self.vitals;
        let fan_share = vitals.fan_rpm.zip(self.card.max_fan_rpm).map(|(now, most)| 100.0 * now / most);
        let share_of_limit = vitals.power_share.zip(self.nvidia.full_watts).map(|(share, full)| share * full);
        GpuReading {
            celsius: self.nvidia.celsius.or(vitals.celsius),
            load: self.load,
            watts: self.amd.watts.or(share_of_limit).or(self.nvidia.watts),
            megahertz: self.megahertz,
            fan_rpm: self.amd.fan_rpm.or(vitals.fan_rpm),
            fan_percent: self.amd.fan_percent.or(fan_share),
            ..self.known()
        }
    }

    /// The next load needs the running times from just before it, also when the card wakes up.
    fn let_go(&mut self, load: Ask) {
        if load != Ask::No {
            self.card.load();
        }
        self.driver = None;
    }

    /// The temperature from before says nothing about now.
    fn asleep(&mut self) -> GpuReading {
        self.load = Some(0.0);
        self.megahertz = None;
        self.rest = Rest::default();
        self.nvidia.celsius = None;
        self.nvidia.watts = None;
        GpuReading { load: self.load, watts: Some(0.0), ..self.known() }
    }

    fn known(&self) -> GpuReading {
        GpuReading {
            name: self.card.name.clone(),
            built_in: self.card.built_in,
            max_watts: self.nvidia.full_watts,
            memory_gib: self.memory_gib,
            memory_total_gib: Some(self.card.memory as f64 / GIB).filter(|gib| *gib > 0.0),
            ..Default::default()
        }
    }

    fn ask(&mut self, now: Instant, power_share: Option<f64>) {
        if self.card.can_sleep {
            self.load = self.card.load();
            if !self.rest.allows(now, self.load) {
                return;
            }
        }
        match self.driver.get_or_insert_with(|| Driver::open(&self.card)) {
            Driver::Nvidia { driver, library } => {
                self.nvidia.ask(&self.card, library, power_share);
                let load = driver.as_ref().and_then(NvidiaDriver::load);
                self.load_from = load.and(power_share).map(|share| (now, share));
                self.use_load(load);
            }
            Driver::Amd(driver) => {
                self.amd = driver.read();
                self.use_load(self.amd.load);
            }
            Driver::None => self.use_load(None),
        }
        // Closing it later could wake the card up.
        if self.rest.has_begun() {
            self.driver = None;
        }
    }

    fn use_load(&mut self, of_driver: Option<f64>) {
        if of_driver.is_some() {
            self.load = of_driver;
        } else if !self.card.can_sleep {
            self.load = self.card.load();
        }
    }

    /// Only known for NVIDIA, whose power is always up to date. AMD's comes with the load. What
    /// the card itself says is an average since the last time, which the power does not vouch for.
    fn is_load_the_same(&self, now: Instant, power_share: Option<f64>) -> bool {
        self.card.maker == Maker::Nvidia && draws_the_same(self.load_from, now, power_share)
    }
}

impl NvidiaReading {
    fn ask(&mut self, card: &Card, library: &mut Option<Nvml>, power_share: Option<f64>) {
        if let Some(share) = power_share {
            if !self.told_by_windows {
                *self = NvidiaReading {
                    full_watts: full_power(card.slot, share),
                    told_by_windows: true,
                    ..Default::default()
                };
                *library = None;
            }
        }
        if self.told_by_windows {
            return;
        }
        if library.is_none() {
            *library = Nvml::open(&card.slot.address());
        }
        let told = library.as_ref().and_then(|library| library.read(false, false));
        if told.is_none() {
            *library = None;
        }
        let told = told.unwrap_or_default();
        self.celsius = told.celsius;
        self.watts = told.watts;
        self.full_watts = told.max_watts.or(self.full_watts);
    }
}

/// Whether a card seems asleep. Some take a nap every other second, and others wake up for a
/// moment now and then. That would make the numbers jump, and asking the driver in that moment
/// would keep the card awake for longer.
#[derive(Default)]
struct Sleep {
    seems_asleep: Option<bool>,
    differs_since: Option<Instant>,
}

impl Sleep {
    fn follow(&mut self, is_asleep: bool, now: Instant) -> bool {
        const MOMENT: Duration = Duration::from_secs(5);
        let seems_asleep = *self.seems_asleep.get_or_insert(is_asleep);
        if is_asleep == seems_asleep {
            self.differs_since = None;
            return seems_asleep;
        }
        let since = *self.differs_since.get_or_insert(now);
        if now.saturating_duration_since(since) < MOMENT {
            return seems_asleep;
        }
        *self = Sleep { seems_asleep: Some(is_asleep), differs_since: None };
        is_asleep
    }
}

/// Leaves the driver of a laptop's card alone while the card has nothing to do, so it can fall
/// asleep.
#[derive(Default)]
struct Rest {
    until: Option<Instant>,
}

impl Rest {
    fn has_begun(&self) -> bool {
        self.until.is_some()
    }

    fn allows(&mut self, now: Instant, load: Option<f64>) -> bool {
        const LENGTH: Duration = Duration::from_secs(15);
        const WORK: f64 = 1.0;
        let works = load.is_some_and(|percent| percent >= WORK);
        if !works && self.until.is_some_and(|until| now < until) {
            return false;
        }
        self.until = (!works).then(|| now + LENGTH);
        true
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
    fn a_nap_is_not_shown() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut sleep = Sleep::default();
        assert!(!sleep.follow(false, start), "it is awake from the beginning");
        assert!(!sleep.follow(true, after(1)));
        assert!(!sleep.follow(true, after(5)));
        assert!(sleep.follow(true, after(6)));
    }

    #[test]
    fn a_card_that_wakes_up_for_a_moment_is_left_alone() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut sleep = Sleep::default();
        assert!(sleep.follow(true, start), "it is asleep from the beginning");
        assert!(sleep.follow(false, after(10)));
        assert!(sleep.follow(false, after(14)));
        assert!(sleep.follow(true, after(15)));
        assert!(sleep.follow(false, after(16)), "the moments do not add up");
        assert!(sleep.follow(false, after(20)));
        assert!(!sleep.follow(false, after(21)), "now it has work");
    }

    #[test]
    fn a_card_without_work_is_left_alone() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut rest = Rest::default();
        assert!(rest.allows(start, None), "it was never asked");
        assert!(!rest.allows(after(14), Some(0.3)));
        assert!(rest.allows(after(15), Some(0.0)));
        assert!(rest.allows(after(16), Some(40.0)), "work ends the rest");
        assert!(rest.allows(after(17), Some(0.0)), "the last power was that of the work");
        assert!(!rest.allows(after(18), Some(0.0)));
    }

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
