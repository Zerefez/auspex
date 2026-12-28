//! Reads a Ryzen CPU. Nothing here changes a clock, voltage or limit.

use super::registers::*;
use crate::platform::{thread, BusLock, PawnIo};
use std::time::Instant;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::GetSystemTimes;

const MODULE: &[u8] = include_bytes!("../../../modules/AMDFamily17.bin");

const APERF: u64 = 0xC000_00E8;
const PSTATE_NOW: u64 = 0xC001_0293;
const POWER_UNIT: u64 = 0xC001_0299;
const PACKAGE_ENERGY: u64 = 0xC001_029B;
const PACKAGE_TEMPERATURE: u64 = 0x59800;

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
    energy: Option<(Instant, u32)>,
    times: Option<(u64, u64)>,
    cycles: Vec<Option<(Instant, u64)>>,
}

/// The parts that need the PawnIO driver.
struct Chip {
    pawn: PawnIo,
    pci: BusLock,
    chiplets: Option<u64>,
    joules_per_step: f64,
}

impl Chip {
    fn open() -> Result<Self, String> {
        let (family, model) = family_model(core::arch::x86_64::__cpuid(1).eax);
        if !matches!(family, 0x17 | 0x19 | 0x1A) {
            return Err(format!("not a Ryzen CPU (family {family:#x})"));
        }
        let pawn = PawnIo::load(MODULE)?;
        let unit = pawn.get("ioctl_read_msr", &[POWER_UNIT]).ok_or("the CPU did not answer")?;
        Ok(Chip {
            pci: BusLock::pci().ok_or("could not open the shared PCI lock")?,
            chiplets: chiplet_address(family, model),
            joules_per_step: energy_unit(unit),
            pawn,
        })
    }

    fn msr(&self, register: u64) -> Option<u64> {
        self.pawn.get("ioctl_read_msr", &[register])
    }

    fn smn(&self, address: u64) -> Option<u32> {
        let _bus = self.pci.take()?;
        self.pawn.get("ioctl_read_smn", &[address]).map(|v| v as u32)
    }
}

impl CpuSensor {
    pub fn open() -> Self {
        let (chip, problem) = match Chip::open() {
            Ok(chip) => (Some(chip), None),
            Err(why) => (None, Some(why)),
        };
        let cycles = vec![None; thread::logical_cpus() as usize];
        CpuSensor { chip, problem, energy: None, times: None, cycles }
    }

    /// Why temperature, power and clocks are missing, if they are.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn celsius(&self) -> Option<f64> {
        package_celsius(self.chip.as_ref()?.smn(PACKAGE_TEMPERATURE)?)
    }

    /// The hottest chiplet.
    pub fn chiplet_celsius(&self) -> Option<f64> {
        let chip = self.chip.as_ref()?;
        let first = chip.chiplets?;
        (0..2).filter_map(|i| chiplet_celsius(chip.smn(first + i * 4)?)).reduce(f64::max)
    }

    /// Average since the previous call.
    pub fn watts(&mut self) -> Option<f64> {
        let chip = self.chip.as_ref()?;
        let now = (Instant::now(), chip.msr(PACKAGE_ENERGY)? as u32);
        let before = self.energy.replace(now)?;
        watts(before.1, now.1, chip.joules_per_step, (now.0 - before.0).as_secs_f64())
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
        let Some(chip) = self.chip.as_ref() else { return Clocks::default() };
        let (mut requested, mut effective) = (Vec::new(), Vec::new());
        for (cpu, before) in self.cycles.iter_mut().enumerate() {
            let visit = || (chip.msr(PSTATE_NOW), chip.msr(APERF).map(|cycles| (Instant::now(), cycles)));
            let (pstate, now) = thread::on_cpu(cpu as u32, visit).unwrap_or_default();
            requested.extend(pstate.and_then(requested_megahertz));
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
    (megahertz < 8000.0).then_some(megahertz)
}

fn mean(values: &[f64]) -> Option<f64> {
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
