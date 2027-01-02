//! Reads the CPU through what the Linux kernel offers every user. Nothing here changes a
//! clock, voltage or limit.

use super::{mean, BuiltInGraphics, Clocks, HIGHEST_MEGAHERTZ};
use crate::platform::{sysfs, Hwmon};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Where most chips slow themselves down, if they don't say.
const MAX_CELSIUS: f64 = 95.0;

const POWERCAP: &str = "/sys/class/powercap";

/// The drivers with the temperature of a CPU, and how each calls that of the whole chip. On
/// some Ryzens `Tctl` is higher than the real one, `Tdie`.
const CHIPS: [(&str, &[&str]); 4] = [
    ("k10temp", &["Tdie", "Tctl"]),
    ("zenpower", &["Tdie", "Tctl"]),
    ("coretemp", &["Package id 0", "Physical id 0"]),
    ("cpu_thermal", &[]),
];

/// Always no: Linux has the drivers, so there is none to add.
pub fn is_supported() -> bool {
    false
}

pub fn name() -> String {
    std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|text| name_in(&text)).unwrap_or_default()
}

fn name_in(cpuinfo: &str) -> Option<String> {
    let mut facts = cpuinfo.lines().filter_map(|line| line.split_once(':'));
    facts.find(|(key, _)| key.trim() == "model name").map(|(_, value)| value.trim().into())
}

/// The files with the energy that each chip has used. On most PCs only administrators may read them.
pub fn energy_counters() -> Vec<PathBuf> {
    Package::all(Path::new(POWERCAP)).into_iter().map(|package| package.counter).collect()
}

pub struct CpuSensor {
    celsius: Option<PathBuf>,
    max_celsius: f64,
    packages: Vec<Package>,
    /// A file with the clock of each processor.
    clocks: Vec<PathBuf>,
    times: Option<(u64, u64)>,
}

impl CpuSensor {
    pub fn open() -> Self {
        let (celsius, max_celsius) = temperature(&Hwmon::all());
        CpuSensor {
            celsius,
            max_celsius: max_celsius.unwrap_or(MAX_CELSIUS),
            packages: Package::all(Path::new(POWERCAP)),
            clocks: clocks(Path::new("/sys/devices/system/cpu")),
            times: None,
        }
    }

    /// Why the temperature is missing, if it is.
    pub fn problem(&self) -> Option<&str> {
        self.celsius.is_none().then_some("the kernel has no temperature for this CPU")
    }

    pub fn celsius(&self) -> Option<f64> {
        sysfs::number(self.celsius.as_ref()?).map(|milli| milli / 1000.0)
    }

    pub fn max_celsius(&self) -> f64 {
        self.max_celsius
    }

    /// Average since the previous call, if the user may read it.
    pub fn watts(&mut self) -> Option<f64> {
        // Each has to be asked, even if one has no answer yet.
        let each: Vec<_> = self.packages.iter_mut().map(|package| package.watts(Instant::now())).collect();
        each.into_iter().reduce(|a, b| Some(a? + b?)).flatten()
    }

    /// The counters are for the whole chip, with its built-in graphics.
    pub fn cores_only(&self) -> bool {
        false
    }

    /// Nothing, since only administrators may read it. The driver of AMD's tells its own.
    pub fn graphics(&mut self) -> BuiltInGraphics {
        BuiltInGraphics::default()
    }

    /// Percent since the previous call, over all processors.
    pub fn load(&mut self) -> Option<f64> {
        let now = times(&std::fs::read_to_string("/proc/stat").ok()?)?;
        let before = self.times.replace(now)?;
        let total = now.1.checked_sub(before.1).filter(|total| *total > 0)?;
        let idle = now.0.saturating_sub(before.0);
        Some((100.0 * (1.0 - idle as f64 / total as f64)).clamp(0.0, 100.0))
    }

    /// Visits every processor for a moment, so call it only when clocks are shown.
    pub fn clocks(&mut self) -> Clocks {
        let mut each: Vec<_> =
            self.clocks.iter().filter_map(sysfs::number).map(|kilohertz| kilohertz / 1000.0).collect();
        if each.is_empty() {
            each = clocks_in(&std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default());
        }
        each.retain(|megahertz| (1.0..HIGHEST_MEGAHERTZ).contains(megahertz));
        Clocks { average: mean(&each), fastest: each.iter().copied().reduce(f64::max), effective: None }
    }
}

/// The file with the temperature of the whole chip, and where it slows itself down.
fn temperature(all: &[Hwmon]) -> (Option<PathBuf>, Option<f64>) {
    for (name, labels) in CHIPS {
        let Some(chip) = all.iter().find(|chip| chip.name() == name) else { continue };
        let labelled = labels.iter().find_map(|label| chip.labelled("temp", |text| text == *label));
        let Some(number) = labelled.or_else(|| chip.numbers("temp").into_iter().next()) else { continue };
        // Ryzens have none, and on ARM it can be where the PC switches itself off.
        let limit = chip.read(&format!("temp{number}_crit")).filter(|_| name == "coretemp");
        return (Some(chip.file(&format!("temp{number}_input"))), limit.map(|milli| milli / 1000.0));
    }
    (None, None)
}

fn clocks(cpus: &Path) -> Vec<PathBuf> {
    let is_cpu = |name: &str| name.strip_prefix("cpu").is_some_and(|number| number.parse::<u32>().is_ok());
    let folders = sysfs::folder(cpus).into_iter().filter(|(name, _)| is_cpu(name));
    folders.map(|(_, path)| path.join("cpufreq/scaling_cur_freq")).filter(|file| file.exists()).collect()
}

/// The same from `/proc/cpuinfo`, which virtual PCs have too.
fn clocks_in(cpuinfo: &str) -> Vec<f64> {
    let facts = cpuinfo.lines().filter_map(|line| line.split_once(':'));
    facts.filter(|(key, _)| key.trim() == "cpu MHz").filter_map(|(_, value)| value.trim().parse().ok()).collect()
}

/// (idle, total) time of all processors, from `/proc/stat`.
fn times(stat: &str) -> Option<(u64, u64)> {
    // What guests used comes after these, and is already part of the user's time.
    const KINDS: usize = 8;
    const IDLE: usize = 3;
    const WAITING_FOR_DISK: usize = 4;
    let line = stat.lines().next()?.strip_prefix("cpu ")?;
    let times: Vec<u64> = line.split_whitespace().take(KINDS).map_while(|time| time.parse().ok()).collect();
    Some((times.get(IDLE)? + times.get(WAITING_FOR_DISK).unwrap_or(&0), times.iter().sum()))
}

/// The energy counter of one chip, in microjoules. Ryzens use the one named after Intel too.
struct Package {
    counter: PathBuf,
    /// Where it starts again from zero.
    range: f64,
    before: Option<(Instant, f64)>,
}

impl Package {
    fn all(powercap: &Path) -> Vec<Package> {
        // Parts of a chip have a second number, and some laptops list the chip again as
        // "intel-rapl-mmio".
        let is_whole = |name: &str| name.strip_prefix("intel-rapl:").is_some_and(|rest| !rest.contains(':'));
        let folders = sysfs::folder(powercap).into_iter().filter(|(name, _)| is_whole(name));
        let packages =
            folders.filter(|(_, path)| sysfs::text(path.join("name")).is_some_and(|name| name.starts_with("package")));
        packages
            .map(|(_, path)| Package {
                range: sysfs::number(path.join("max_energy_range_uj")).unwrap_or_default(),
                counter: path.join("energy_uj"),
                before: None,
            })
            .collect()
    }

    fn watts(&mut self, now: Instant) -> Option<f64> {
        let now = (now, sysfs::number(&self.counter)?);
        let before = self.before.replace(now)?;
        let seconds = now.0.duration_since(before.0).as_secs_f64();
        let used = now.1 - before.1;
        let microjoules = if used < 0.0 { used + self.range } else { used };
        (microjoules >= 0.0 && seconds > 0.0).then_some(microjoules / 1e6 / seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sysfs::Sample;
    use std::time::Duration;

    #[test]
    fn a_ryzen_and_an_intel_say_how_hot_the_whole_chip_is() {
        let ryzen = Sample::new(&[
            ("hwmon0/name", "nvme"),
            ("hwmon0/temp1_input", "30850"),
            ("hwmon3/name", "k10temp"),
            ("hwmon3/temp1_label", "Tctl"),
            ("hwmon3/temp1_input", "62375"),
            ("hwmon3/temp3_label", "Tccd1"),
            ("hwmon3/temp3_input", "48000"),
        ]);
        let (file, limit) = temperature(&Hwmon::all_in(ryzen.path()));
        assert_eq!((sysfs::number(file.unwrap()), limit), (Some(62375.0), None));

        let intel = Sample::new(&[
            ("hwmon1/name", "coretemp"),
            ("hwmon1/temp2_label", "Core 0"),
            ("hwmon1/temp2_input", "41000"),
            ("hwmon1/temp1_label", "Package id 0"),
            ("hwmon1/temp1_input", "45000"),
            ("hwmon1/temp1_crit", "100000"),
        ]);
        let (file, limit) = temperature(&Hwmon::all_in(intel.path()));
        assert_eq!((sysfs::number(file.unwrap()), limit), (Some(45000.0), Some(100.0)));

        let none = Sample::new(&[("hwmon0/name", "acpitz"), ("hwmon0/temp1_input", "27800")]);
        assert_eq!(temperature(&Hwmon::all_in(none.path())), (None, None), "it can be any place inside");
    }

    #[test]
    fn power_is_that_of_every_chip_but_not_of_its_parts() {
        let powercap = Sample::new(&[
            ("intel-rapl:0/name", "package-0"),
            ("intel-rapl:0/energy_uj", "1000000"),
            ("intel-rapl:0/max_energy_range_uj", "65000000"),
            ("intel-rapl:0:0/name", "core"),
            ("intel-rapl:1/name", "psys"),
            ("intel-rapl-mmio:0/name", "package-0"),
        ]);
        let mut packages = Package::all(powercap.path());
        assert_eq!(packages.len(), 1);
        let (package, start) = (&mut packages[0], Instant::now());
        assert_eq!(package.watts(start), None, "it takes two to begin with");
        powercap.write("intel-rapl:0/energy_uj", "61000000");
        assert_eq!(package.watts(start + Duration::from_secs(2)), Some(30.0));
        powercap.write("intel-rapl:0/energy_uj", "6000000");
        assert_eq!(package.watts(start + Duration::from_secs(3)), Some(10.0), "the counter started again");
    }

    #[test]
    fn waiting_for_a_disk_is_not_work() {
        let stat = "cpu  100 5 50 800 40 1 4 0 7 0\ncpu0 1 2 3 4 5 6 7 8 9 10\n";
        assert_eq!(times(stat), Some((840, 1000)));
        assert_eq!(times(""), None);
    }

    #[test]
    fn only_processors_have_a_clock() {
        let cpus = Sample::new(&[
            ("cpu0/cpufreq/scaling_cur_freq", "4200000"),
            ("cpu10/cpufreq/scaling_cur_freq", "5100000"),
            ("cpu2/topology/core_id", "2"),
            ("cpufreq/policy0/scaling_cur_freq", "1"),
        ]);
        let mut sensor =
            CpuSensor { celsius: None, max_celsius: 0.0, packages: vec![], clocks: clocks(cpus.path()), times: None };
        assert_eq!((sensor.clocks().fastest, sensor.clocks().average), (Some(5100.0), Some(4650.0)));
    }

    #[test]
    fn a_virtual_pc_has_its_clocks_elsewhere() {
        let text = "processor\t: 0\ncpu MHz\t\t: 4699.998\n\nprocessor\t: 1\ncpu MHz\t\t: 4200.000\n";
        assert_eq!(clocks_in(text), [4699.998, 4200.0]);
    }

    #[test]
    fn the_name_is_that_of_the_first_processor() {
        let text = "processor\t: 0\nmodel\t\t: 68\nmodel name\t: AMD Ryzen 7 9800X3D 8-Core Processor\n";
        assert_eq!(name_in(text).as_deref(), Some("AMD Ryzen 7 9800X3D 8-Core Processor"));
        assert_eq!(name_in("processor\t: 0\n"), None);
    }
}
