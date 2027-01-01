use super::card::{could_sleep, Card};
use super::nvml::Nvml;
use super::{Ask, GpuReading, Kind, GIB};
use crate::platform::{sysfs, Hwmon};
use std::time::{Duration, Instant};

/// How long a laptop's card without work is left alone, so it can fall asleep.
const REST: Duration = Duration::from_secs(15);

/// One graphics card of any maker. The kernel knows most of them, and NVIDIA's library the rest.
pub struct GpuSensor {
    card: Card,
    source: Source,
    load: Option<f64>,
    megahertz: Option<f64>,
    /// Until when it is left alone, and what it said before.
    rest: Option<(Instant, GpuReading)>,
}

enum Source {
    Kernel(Kernel),
    /// Empty until the card is awake, because opening the library would wake it.
    Nvidia(Option<Nvml>),
}

impl GpuSensor {
    pub fn open(kind: Kind) -> Option<Self> {
        Card::find(kind).map(GpuSensor::new)
    }

    fn new(card: Card) -> Self {
        let source = if card.driver == "nvidia" { Source::Nvidia(None) } else { Source::Kernel(Kernel::open(&card)) };
        GpuSensor { card, source, load: None, megahertz: None, rest: None }
    }

    /// Everything except the history and tone, which need earlier readings. The last load and
    /// clock stay if they are not asked for.
    /// `None` means that the card is gone and has to be opened again.
    pub fn read(&mut self, load: Ask, with_clock: bool) -> Option<GpuReading> {
        if !self.card.folder.exists() {
            return None;
        }
        let known = GpuReading { name: self.card.name.clone(), built_in: self.card.built_in, ..Default::default() };
        if self.card.is_asleep() {
            self.let_go();
            return Some(GpuReading { load: Some(0.0), ..known });
        }
        if let Some((_, before)) = self.rest.as_ref().filter(|(until, _)| Instant::now() < *until) {
            return Some(before.clone());
        }
        let now = match &mut self.source {
            Source::Kernel(kernel) => kernel.read(load != Ask::No, with_clock),
            Source::Nvidia(library) => {
                if library.is_none() {
                    *library = Nvml::open(&self.card.address);
                }
                of_nvidia(library.as_ref()?, load != Ask::No, with_clock)?
            }
        };
        self.load = if load == Ask::No { self.load } else { now.load };
        self.megahertz = if with_clock { now.megahertz } else { self.megahertz };
        let GpuReading { name, built_in, .. } = known;
        let now = GpuReading { name, built_in, load: self.load, megahertz: self.megahertz, ..now };
        if now.load == Some(0.0) && could_sleep(&self.card.folder) {
            self.let_go();
            self.rest = Some((Instant::now() + REST, now.clone()));
        }
        Some(now)
    }

    /// An open library keeps a card awake.
    fn let_go(&mut self) {
        self.rest = None;
        if let Source::Nvidia(library) = &mut self.source {
            *library = None;
        }
    }
}

/// `None` if the driver does not answer any more, as after an update.
fn of_nvidia(card: &Nvml, with_load: bool, with_clock: bool) -> Option<GpuReading> {
    let memory = card.memory();
    Some(GpuReading {
        celsius: Some(card.celsius()?),
        load: with_load.then(|| card.load()).flatten(),
        watts: card.watts(),
        max_watts: card.max_watts(),
        megahertz: with_clock.then(|| card.megahertz()).flatten(),
        memory_gib: memory.map(|(used, _)| used / GIB),
        memory_total_gib: memory.map(|(_, total)| total / GIB),
        fan_rpm: card.fan_rpm(),
        fan_percent: card.fan_percent(),
        ..Default::default()
    })
}

/// The files of AMD's driver, of both of Intel's, and of the free one for NVIDIA. Each has only
/// some of them.
struct Kernel {
    folder: std::path::PathBuf,
    /// The card among the devices that draw, where Intel's older driver keeps the clock.
    drawing: Option<std::path::PathBuf>,
    chip: Option<Hwmon>,
    temperature: Option<u32>,
    energy: Option<(Instant, f64)>,
}

impl Kernel {
    fn open(card: &Card) -> Self {
        let chip = Hwmon::all_in(&card.folder.join("hwmon")).into_iter().next();
        let temperature = chip.as_ref().and_then(|chip| {
            let of_chip = chip.labelled("temp", |label| matches!(label, "edge" | "pkg"));
            of_chip.or_else(|| chip.numbers("temp").into_iter().next())
        });
        let is_card = |name: &str| name.strip_prefix("card").is_some_and(|number| number.parse::<u32>().is_ok());
        let drawing = sysfs::folder(card.folder.join("drm")).into_iter().find(|(name, _)| is_card(name));
        Kernel { folder: card.folder.clone(), drawing: drawing.map(|(_, path)| path), chip, temperature, energy: None }
    }

    fn read(&mut self, with_load: bool, with_clock: bool) -> GpuReading {
        let of_chip = |name: &str| self.chip.as_ref().and_then(|chip| chip.read(name));
        let of_card = |name: &str| sysfs::number(self.folder.join(name));
        let fan_rpm = of_chip("fan1_input");
        let of_fastest = fan_rpm.zip(of_chip("fan1_max").filter(|most| *most > 0.0));
        let fan_percent = of_fastest.map(|(now, most)| 100.0 * now / most);
        let watts = of_chip("power1_average").or_else(|| of_chip("power1_input")).map(|micro| micro / 1e6);
        let max_watts = of_chip("power1_cap").map(|micro| micro / 1e6);
        let energy = of_chip("energy1_input");
        GpuReading {
            celsius: self.temperature.and_then(|number| of_chip(&format!("temp{number}_input"))).map(|t| t / 1000.0),
            load: with_load.then(|| of_card("gpu_busy_percent")).flatten(),
            max_watts: max_watts.filter(|watts| *watts > 0.0),
            megahertz: with_clock.then(|| self.megahertz()).flatten(),
            memory_gib: of_card("mem_info_vram_used").map(|bytes| bytes / GIB),
            memory_total_gib: of_card("mem_info_vram_total").map(|bytes| bytes / GIB).filter(|gib| *gib > 0.0),
            fan_rpm,
            fan_percent: fan_percent.or_else(|| of_chip("pwm1").map(|step| step / 255.0 * 100.0)),
            watts: watts.or_else(|| self.watts_from(energy?, Instant::now())),
            ..Default::default()
        }
    }

    fn megahertz(&self) -> Option<f64> {
        let of_amd = || self.chip.as_ref()?.read("freq1_input").map(|hertz| hertz / 1e6);
        let of_intel = || sysfs::number(self.drawing.as_ref()?.join("gt_cur_freq_mhz"));
        let of_newer_intel = || sysfs::number(self.folder.join("tile0/gt0/freq0/act_freq"));
        of_amd().or_else(of_intel).or_else(of_newer_intel)
    }

    /// Average since the previous call. Intel's cards count microjoules.
    fn watts_from(&mut self, energy: f64, now: Instant) -> Option<f64> {
        let before = self.energy.replace((now, energy))?;
        let seconds = now.duration_since(before.0).as_secs_f64();
        (energy >= before.1 && seconds > 0.0).then_some((energy - before.1) / 1e6 / seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sysfs::Sample;

    fn sensor(pc: &Sample) -> GpuSensor {
        GpuSensor::new(Card::of(pc.path().into()))
    }

    #[test]
    fn a_radeon_tells_everything_through_files() {
        let pc = Sample::new(&[
            ("gpu_busy_percent", "37"),
            ("mem_info_vram_used", "2147483648"),
            ("mem_info_vram_total", "17163091968"),
            ("hwmon/hwmon2/name", "amdgpu"),
            ("hwmon/hwmon2/temp1_label", "edge"),
            ("hwmon/hwmon2/temp1_input", "51000"),
            ("hwmon/hwmon2/temp2_label", "junction"),
            ("hwmon/hwmon2/temp2_input", "63000"),
            ("hwmon/hwmon2/power1_average", "84000000"),
            ("hwmon/hwmon2/power1_cap", "263000000"),
            ("hwmon/hwmon2/freq1_input", "2104000000"),
            ("hwmon/hwmon2/fan1_input", "1100"),
            ("hwmon/hwmon2/fan1_max", "3300"),
        ]);
        let mut sensor = sensor(&pc);
        let r = sensor.read(Ask::Yes, true).unwrap();
        assert_eq!((r.celsius, r.load, r.watts, r.max_watts), (Some(51.0), Some(37.0), Some(84.0), Some(263.0)));
        assert_eq!((r.megahertz, r.memory_gib, r.fan_rpm), (Some(2104.0), Some(2.0), Some(1100.0)));
        assert_eq!(r.fan_percent.map(f64::round), Some(33.0));
        pc.write("gpu_busy_percent", "90");
        let r = sensor.read(Ask::No, false).unwrap();
        assert_eq!((r.load, r.megahertz), (Some(37.0), Some(2104.0)), "the last ones stay if nobody asks");
    }

    #[test]
    fn a_sleeping_card_is_not_asked() {
        let pc = Sample::new(&[("power/runtime_status", "suspended"), ("gpu_busy_percent", "37")]);
        let r = sensor(&pc).read(Ask::Yes, true).unwrap();
        assert_eq!((r.load, r.celsius), (Some(0.0), None));
        pc.write("power/runtime_status", "active");
        assert_eq!(sensor(&pc).read(Ask::Yes, true).unwrap().load, Some(37.0));
    }

    #[test]
    fn a_card_without_work_may_fall_asleep() {
        let pc = Sample::new(&[("power/control", "auto"), ("gpu_busy_percent", "0")]);
        let mut resting = sensor(&pc);
        resting.read(Ask::Yes, true).unwrap();
        pc.write("gpu_busy_percent", "50");
        assert_eq!(resting.read(Ask::Yes, true).unwrap().load, Some(0.0), "it is left alone");

        pc.write("gpu_busy_percent", "0");
        pc.write("drm/card1/card1-DP-1/status", "connected");
        let mut with_screen = sensor(&pc);
        with_screen.read(Ask::Yes, true).unwrap();
        pc.write("gpu_busy_percent", "50");
        assert_eq!(with_screen.read(Ask::Yes, true).unwrap().load, Some(50.0), "a screen keeps it awake");
    }

    #[test]
    fn an_intel_card_counts_its_energy() {
        let pc = Sample::new(&[
            ("drm/card1/gt_cur_freq_mhz", "1550"),
            ("drm/card1/card1-DP-1/status", "connected"),
            ("hwmon/hwmon5/name", "i915"),
            ("hwmon/hwmon5/energy1_input", "1000000"),
        ]);
        let mut kernel = Kernel::open(&Card::of(pc.path().into()));
        assert_eq!(kernel.megahertz(), Some(1550.0));
        let start = Instant::now();
        assert_eq!(kernel.watts_from(1e6, start), None);
        assert_eq!(kernel.watts_from(41e6, start + std::time::Duration::from_secs(2)), Some(20.0));
    }

    #[test]
    fn a_card_that_is_gone_has_to_be_opened_again() {
        let pc = Sample::new(&[("gpu_busy_percent", "1")]);
        let mut sensor = sensor(&pc);
        drop(pc);
        assert!(sensor.read(Ask::Yes, true).is_none());
    }
}
