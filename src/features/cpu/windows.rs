//! What Windows itself knows about the CPU, for PCs where PawnIO doesn't help.
//!
//! It has no temperature worth showing: what some PCs report as a thermal zone can be any
//! place inside, and on some it never changes.

use super::{mean, Clocks, HIGHEST_MEGAHERTZ};
use crate::platform::counters::{Counters, Values};

pub struct WindowsCpu {
    clocks: Option<Counters>,
    /// Only some PCs have a meter for this.
    meters: Option<Counters>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Watts {
    pub value: f64,
    /// ARM chips have a meter for the CPU alone. Those of Intel and AMD are for the whole
    /// chip, with its built-in graphics.
    pub cores_only: bool,
    /// The part of the built-in graphics, if that has a meter of its own. A chip without them
    /// can have the meter too, which then never leaves zero.
    pub graphics: Option<f64>,
}

impl WindowsCpu {
    pub fn open() -> Self {
        let clocks =
            [r"\Processor Information(*)\% Processor Performance", r"\Processor Information(*)\Processor Frequency"];
        WindowsCpu { clocks: Counters::open(&clocks), meters: Counters::open(&[r"\Energy Meter(*)\Power"]) }
    }

    pub fn clocks(&mut self) -> Clocks {
        match self.clocks.as_mut().and_then(Counters::read).as_deref() {
            Some([performance, nominal]) => clocks(performance, nominal),
            _ => Clocks::default(),
        }
    }

    /// Average since the previous call.
    pub fn watts(&mut self) -> Option<Watts> {
        watts(&self.meters.as_mut()?.read()?.pop()?)
    }
}

/// Windows knows how fast each processor works in percent of its nominal clock, which can
/// differ between the processors of one chip.
fn clocks(performance: &Values, nominal: &Values) -> Clocks {
    let each: Vec<f64> = performance
        .iter()
        .filter(|(name, _)| !name.contains("_Total"))
        .filter_map(|(name, percent)| {
            let (_, megahertz) = nominal.iter().find(|(other, _)| other == name)?;
            Some(megahertz * percent / 100.0)
        })
        .filter(|megahertz| *megahertz > 0.0 && *megahertz < HIGHEST_MEGAHERTZ)
        .collect();
    Clocks { average: mean(&each), fastest: each.iter().copied().reduce(f64::max), effective: None }
}

/// From milliwatts for each meter. Intel and AMD name them after the chip, such as
/// `RAPL_Package0_PKG`. For others Microsoft asks for `CPU`, or a `CPU_` for each part:
/// https://learn.microsoft.com/windows-hardware/drivers/powermeter/rail_naming
fn watts(meters: &Values) -> Option<Watts> {
    let sum = |wanted: &dyn Fn(&str) -> bool| {
        let milliwatts: f64 = meters.iter().filter(|(name, _)| wanted(&name.to_uppercase())).map(|(_, mw)| mw).sum();
        (milliwatts > 0.0).then_some(milliwatts / 1000.0)
    };
    let is_part = |name: &str, part| name.starts_with("RAPL_PACKAGE") && name.ends_with(part);
    if let Some(value) = sum(&|name| is_part(name, "_PKG")) {
        let has_graphics = meters.iter().any(|(name, _)| is_part(&name.to_uppercase(), "_PP1"));
        let graphics = has_graphics.then(|| sum(&|name| is_part(name, "_PP1")).unwrap_or(0.0));
        return Some(Watts { value, cores_only: false, graphics });
    }
    let value = sum(&|name| name == "CPU").or_else(|| sum(&|name| name.starts_with("CPU_")))?;
    Some(Watts { value, cores_only: true, graphics: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(list: &[(&str, f64)]) -> Values {
        list.iter().map(|(name, value)| (name.to_string(), *value)).collect()
    }

    #[test]
    fn the_clock_is_that_of_the_fastest_processor() {
        let performance = values(&[("0,1", 50.0), ("0,0", 110.0), ("0,_Total", 300.0), ("_Total", 300.0)]);
        let nominal = values(&[("0,0", 3000.0), ("0,1", 2000.0), ("0,_Total", 3000.0), ("_Total", 3000.0)]);
        let clocks = clocks(&performance, &nominal);
        assert_eq!(clocks.fastest.map(f64::round), Some(3300.0));
        assert_eq!(clocks.average.map(f64::round), Some(2150.0));
    }

    #[test]
    fn a_clock_that_cant_be_is_left_out() {
        let nominal = values(&[("0,0", 3000.0), ("0,1", 3000.0), ("0,2", 0.0)]);
        let performance = values(&[("0,0", 0.0), ("0,1", 900.0), ("0,2", 100.0), ("0,3", 100.0)]);
        assert_eq!(clocks(&performance, &nominal).fastest, None);
    }

    #[test]
    fn the_whole_chip_is_not_added_to_its_cores() {
        let meters =
            [("RAPL_Package0_Core0_CORE", 1430.0), ("RAPL_Package0_PKG", 38000.0), ("RAPL_Package0_DRAM", 3e3)];
        assert_eq!(watts(&values(&meters)), Some(Watts { value: 38.0, cores_only: false, graphics: None }));
        let two = [("rapl_package0_pkg", 38000.0), ("rapl_package1_pkg", 12000.0), ("_Total", 99000.0)];
        assert_eq!(watts(&values(&two)), Some(Watts { value: 50.0, cores_only: false, graphics: None }));
    }

    #[test]
    fn the_graphics_are_a_part_of_the_chip() {
        let meters = [("rapl_package0_pkg", 9500.0), ("rapl_package0_pp0", 4000.0), ("rapl_package0_pp1", 176.0)];
        let expected = Watts { value: 9.5, cores_only: false, graphics: Some(0.176) };
        assert_eq!(watts(&values(&meters)), Some(expected));
        let resting = [("rapl_package0_pkg", 9500.0), ("rapl_package0_pp1", 0.0)];
        assert_eq!(watts(&values(&resting)).unwrap().graphics, Some(0.0));
        assert_eq!(watts(&values(&meters[..2])).unwrap().graphics, None);
    }

    #[test]
    fn an_arm_chip_has_a_meter_for_the_cpu_or_for_each_part() {
        let parts = [("CPU_CLUSTER_0", 1500.0), ("CPU_CLUSTER_1", 2500.0), ("GPU", 900.0), ("SYS", 9000.0)];
        assert_eq!(watts(&values(&parts)), Some(Watts { value: 4.0, cores_only: true, graphics: None }));
        let whole = [("CPU", 5000.0), ("CPU_CLUSTER_0", 1500.0)];
        assert_eq!(watts(&values(&whole)), Some(Watts { value: 5.0, cores_only: true, graphics: None }));
    }

    #[test]
    fn a_meter_that_says_nothing_is_missing() {
        assert_eq!(watts(&values(&[("_Total", 0.0), ("RAPL_Package0_PKG", 0.0)])), None);
        assert_eq!(watts(&Values::new()), None);
    }

    /// A virtual PC may have neither, but what there is has to make sense.
    #[test]
    fn this_pc_answers_with_something_possible() {
        let mut cpu = WindowsCpu::open();
        cpu.clocks();
        cpu.watts();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let (clocks, watts) = (cpu.clocks(), cpu.watts());
        println!("{clocks:?} {watts:?}");
        assert!(clocks.fastest.is_none_or(|megahertz| megahertz > 100.0), "{clocks:?}");
        assert!(watts.is_none_or(|watts| watts.value < 1500.0), "{watts:?}");
    }
}
