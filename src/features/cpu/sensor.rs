//! Reads an AMD Ryzen or Intel CPU. Nothing here changes a clock, voltage or limit.

use super::registers::*;
use super::windows::WindowsCpu;
use crate::platform::{thread, BusLock, PawnIo};
use std::time::Instant;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::GetSystemTimes;

const RYZEN_MODULE: &[u8] = include_bytes!("../../../modules/AMDFamily17.bin");
const INTEL_MODULE: &[u8] = include_bytes!("../../../modules/IntelMSR.bin");

/// Where Ryzen chips keep things.
mod ryzen {
    pub const APERF: u64 = 0xC000_00E8;
    pub const PSTATE_NOW: u64 = 0xC001_0293;
    pub const POWER_UNIT: u64 = 0xC001_0299;
    pub const PACKAGE_ENERGY: u64 = 0xC001_029B;
    pub const PACKAGE_TEMPERATURE: u64 = 0x59800;
    /// Most desktop parts slow themselves down here.
    pub const MAX_CELSIUS: f64 = 95.0;
}

/// Where Intel chips keep things.
mod intel {
    pub const APERF: u64 = 0xE8;
    pub const PERFORMANCE_NOW: u64 = 0x198;
    pub const TEMPERATURE_TARGET: u64 = 0x1A2;
    pub const PACKAGE_TEMPERATURE: u64 = 0x1B1;
    pub const POWER_UNIT: u64 = 0x606;
    pub const PACKAGE_ENERGY: u64 = 0x611;
}

/// Anything above is a mistake.
pub const HIGHEST_MEGAHERTZ: f64 = 8000.0;

/// In MHz. `effective` counts sleeping cores as zero.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clocks {
    pub average: Option<f64>,
    pub fastest: Option<f64>,
    pub effective: Option<f64>,
}

pub struct CpuSensor {
    chip: Option<Chip>,
    problem: Option<String>,
    /// Stands in for the chip while that is missing.
    windows: Option<WindowsCpu>,
    cores_only: bool,
    energy: Option<(Instant, u32)>,
    times: Option<(u64, u64)>,
    cycles: Vec<Option<(Instant, u64)>>,
}

/// The parts that need the PawnIO driver.
struct Chip {
    pawn: PawnIo,
    joules_per_step: Option<f64>,
    maker: Maker,
}

enum Maker {
    Ryzen { pci: BusLock, family: u32, chiplets: Option<u64> },
    Intel { max_celsius: Option<f64> },
}

#[derive(Clone, Copy)]
enum Model {
    Ryzen { family: u32, model: u32 },
    Intel,
}

/// What the processor says about itself, from its registers EAX to EDX.
#[cfg(target_arch = "x86_64")]
fn cpuid(question: u32) -> [u32; 4] {
    let answer = std::arch::x86_64::__cpuid(question);
    [answer.eax, answer.ebx, answer.ecx, answer.edx]
}

/// Never asked, since PawnIO is not possible there.
#[cfg(not(target_arch = "x86_64"))]
fn cpuid(_question: u32) -> [u32; 4] {
    [0; 4]
}

fn this_cpu() -> Result<Model, String> {
    if !PawnIo::is_possible() {
        return Err("PawnIO has no sensors for this kind of Windows".into());
    }
    let [_, b, c, d] = cpuid(0);
    let (family, model) = family_model(cpuid(1)[0]);
    match [b, d, c].map(u32::to_le_bytes).concat().as_slice() {
        b"AuthenticAMD" if matches!(family, 0x17 | 0x19 | ZEN_5) => Ok(Model::Ryzen { family, model }),
        b"GenuineIntel" => Ok(Model::Intel),
        _ => Err(format!("not a Ryzen or Intel CPU (family {family:#x})")),
    }
}

/// Whether PawnIO would bring the temperature on this PC, and exact power and clocks.
pub fn is_supported() -> bool {
    this_cpu().is_ok()
}

impl Chip {
    fn open() -> Result<Self, String> {
        match this_cpu()? {
            Model::Ryzen { family, model } => Chip::open_ryzen(family, model),
            Model::Intel => Chip::open_intel(),
        }
    }

    fn open_ryzen(family: u32, model: u32) -> Result<Self, String> {
        let pawn = PawnIo::load(RYZEN_MODULE)?;
        let unit = msr(&pawn, ryzen::POWER_UNIT).ok_or("the CPU did not answer")?;
        let pci = BusLock::pci().ok_or("could not open the shared PCI lock")?;
        let maker = Maker::Ryzen { pci, family, chiplets: chiplet_address(family, model) };
        Ok(Chip { pawn, joules_per_step: Some(energy_unit(unit)), maker })
    }

    /// Chips from before 2011 lack some of this, and then only that is missing.
    fn open_intel() -> Result<Self, String> {
        let pawn = PawnIo::load(INTEL_MODULE)?;
        msr(&pawn, intel::PERFORMANCE_NOW).ok_or("the CPU did not answer")?;
        let maker = Maker::Intel { max_celsius: msr(&pawn, intel::TEMPERATURE_TARGET).and_then(intel_max_celsius) };
        Ok(Chip { joules_per_step: msr(&pawn, intel::POWER_UNIT).map(energy_unit), maker, pawn })
    }

    fn celsius(&self) -> Option<f64> {
        match &self.maker {
            Maker::Ryzen { pci, .. } => package_celsius(self.smn(pci, ryzen::PACKAGE_TEMPERATURE)?),
            Maker::Intel { max_celsius } => {
                intel_celsius(msr(&self.pawn, intel::PACKAGE_TEMPERATURE)?, (*max_celsius)?)
            }
        }
    }

    fn chiplet_celsius(&self) -> Option<f64> {
        let Maker::Ryzen { pci, chiplets: Some(first), .. } = &self.maker else { return None };
        (0..2).filter_map(|i| chiplet_celsius(self.smn(pci, first + i * 4)?)).reduce(f64::max)
    }

    fn energy(&self) -> Option<u32> {
        let register = match self.maker {
            Maker::Ryzen { .. } => ryzen::PACKAGE_ENERGY,
            Maker::Intel { .. } => intel::PACKAGE_ENERGY,
        };
        msr(&self.pawn, register).map(|steps| steps as u32)
    }

    /// Of the processor this runs on.
    fn megahertz(&self) -> Option<f64> {
        match self.maker {
            Maker::Ryzen { family, .. } => requested_megahertz(family, msr(&self.pawn, ryzen::PSTATE_NOW)?),
            Maker::Intel { .. } => intel_megahertz(msr(&self.pawn, intel::PERFORMANCE_NOW)?),
        }
    }

    /// How many cycles the processor this runs on has worked.
    fn cycles(&self) -> Option<u64> {
        let register = if matches!(self.maker, Maker::Ryzen { .. }) { ryzen::APERF } else { intel::APERF };
        msr(&self.pawn, register)
    }

    fn smn(&self, pci: &BusLock, address: u64) -> Option<u32> {
        let _bus = pci.take()?;
        self.pawn.get("ioctl_read_smn", &[address]).map(|v| v as u32)
    }
}

fn msr(pawn: &PawnIo, register: u64) -> Option<u64> {
    pawn.get("ioctl_read_msr", &[register])
}

impl CpuSensor {
    pub fn open() -> Self {
        let (chip, problem) = match Chip::open() {
            Ok(chip) => (Some(chip), None),
            Err(why) => (None, Some(why)),
        };
        let cycles = vec![None; thread::logical_cpus() as usize];
        let windows = chip.is_none().then(WindowsCpu::open);
        CpuSensor { chip, problem, windows, cores_only: false, energy: None, times: None, cycles }
    }

    /// Why the temperature is missing, if it is. Power and clocks then come from Windows.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn celsius(&self) -> Option<f64> {
        self.chip.as_ref()?.celsius()
    }

    /// The hottest chiplet of a Ryzen.
    pub fn chiplet_celsius(&self) -> Option<f64> {
        self.chip.as_ref()?.chiplet_celsius()
    }

    /// Where the chip starts to slow itself down.
    pub fn max_celsius(&self) -> f64 {
        match self.chip.as_ref().map(|chip| &chip.maker) {
            Some(Maker::Intel { max_celsius: Some(max) }) => *max,
            _ => ryzen::MAX_CELSIUS,
        }
    }

    /// Average since the previous call.
    pub fn watts(&mut self) -> Option<f64> {
        if let Some(windows) = &mut self.windows {
            let watts = windows.watts()?;
            self.cores_only = watts.cores_only;
            return Some(watts.value);
        }
        let chip = self.chip.as_ref()?;
        let now = (Instant::now(), chip.energy()?);
        let before = self.energy.replace(now)?;
        watts(before.1, now.1, chip.joules_per_step?, (now.0 - before.0).as_secs_f64())
    }

    /// Whether the watts leave out built-in graphics.
    pub fn cores_only(&self) -> bool {
        self.cores_only
    }

    /// Percent since the previous call, over all processors.
    pub fn load(&mut self) -> Option<f64> {
        let now = system_times()?;
        let before = self.times.replace(now)?;
        let total = now.1.checked_sub(before.1).filter(|t| *t > 0)?;
        let idle = now.0.saturating_sub(before.0);
        Some((100.0 * (1.0 - idle as f64 / total as f64)).clamp(0.0, 100.0))
    }

    /// Visits every processor for a moment, so call it only when clocks are shown.
    pub fn clocks(&mut self) -> Clocks {
        if let Some(windows) = &mut self.windows {
            return windows.clocks();
        }
        let Some(chip) = self.chip.as_ref() else { return Clocks::default() };
        let (mut requested, mut effective) = (Vec::new(), Vec::new());
        for (cpu, before) in self.cycles.iter_mut().enumerate() {
            let visit = || (chip.megahertz(), chip.cycles().map(|cycles| (Instant::now(), cycles)));
            let (clock, now) = thread::on_cpu(cpu as u32, visit).unwrap_or_default();
            requested.extend(clock);
            effective.extend(before.zip(now).and_then(|(a, b)| megahertz_between(a, b)));
            *before = now;
        }
        Clocks {
            average: mean(&requested),
            fastest: requested.iter().copied().reduce(f64::max),
            effective: mean(&effective),
        }
    }
}

fn megahertz_between(before: (Instant, u64), now: (Instant, u64)) -> Option<f64> {
    let megahertz = now.1.wrapping_sub(before.1) as f64 / (now.0 - before.0).as_secs_f64() / 1e6;
    (megahertz < HIGHEST_MEGAHERTZ).then_some(megahertz)
}

pub fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

/// (idle, total) time of all processors, in steps of 100 ns.
fn system_times() -> Option<(u64, u64)> {
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut idle, mut kernel, mut user) = (zero, zero, zero);
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    // Kernel time already includes idle time.
    (ok != 0).then(|| (ticks(idle), ticks(kernel) + ticks(user)))
}
