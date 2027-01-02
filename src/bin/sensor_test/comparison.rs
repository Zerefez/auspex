use crate::hwinfo::Reading;
use crate::sensors::Readings;
use std::fmt::Write;

/// Where HWiNFO keeps the same value.
enum Theirs {
    /// (part of the sensor's name, exact label, factor to our unit)
    One(&'static str, &'static str, f64),
    CoreClocks(fn(&[f64]) -> Option<f64>),
}

pub struct Row {
    name: &'static str,
    unit: &'static str,
    ours: fn(&Readings) -> Option<f64>,
    theirs: Theirs,
    /// The largest average difference that still counts as a match.
    tolerance: f64,
    /// Only compare while the CPU load is steady.
    steady_only: bool,
    samples: Vec<(f64, Option<f64>)>,
}

#[rustfmt::skip]
pub fn rows() -> Vec<Row> {
    use Theirs::{CoreClocks, One};
    const MIB: f64 = 1.0 / 1024.0;
    let row = |name, unit, ours, theirs, tolerance| {
        let steady_only = matches!(theirs, CoreClocks(_));
        Row { name, unit, ours, theirs, tolerance, steady_only, samples: Vec::new() }
    };
    vec![
        row("CPU temperature", "°C", |r| r.cpu_celsius, One("CPU", "CPU (Tctl/Tdie)", 1.0), 1.5),
        row("CPU chiplet", "°C", |r| r.chiplet_celsius, One("CPU", "CPU CCD1 (Tdie)", 1.0), 1.5),
        row("CPU power", "W", |r| r.cpu_watts, One("CPU", "CPU Package Power", 1.0), 3.0),
        row("CPU load", "%", |r| r.cpu_load, One("CPU", "Total CPU Usage", 1.0), 2.0),
        row("CPU clock, average", "MHz", |r| r.clocks.average, CoreClocks(mean), 150.0),
        row("CPU clock, fastest", "MHz", |r| r.clocks.fastest, CoreClocks(largest), 100.0),
        row("CPU clock, effective", "MHz", |r| r.clocks.effective, One("CPU", "Average Effective Clock", 1.0), 100.0),
        row("iGPU temperature", "°C", |r| r.built_in_graphics.celsius, One("iGPU", "GPU Core Temperature", 1.0), 1.5),
        row("iGPU power", "W", |r| r.built_in_graphics.watts, One("CPU", "GT Cores Power", 1.0), 0.5),
        row("RAM used", "GB", |r| r.memory_gib, One("", "Physical Memory Used", MIB), 0.2),
        row("GPU temperature", "°C", |r| r.gpu.celsius, One("NVIDIA", "GPU Temperature", 1.0), 1.5),
        row("GPU power", "W", |r| r.gpu.watts, One("NVIDIA", "GPU Power", 1.0), 5.0),
        row("GPU load", "%", |r| r.gpu.load, One("NVIDIA", "GPU Core Load", 1.0), 4.0),
        row("GPU clock", "MHz", |r| r.gpu.megahertz, One("NVIDIA", "GPU Clock", 1.0), 50.0),
        row("VRAM used", "GB", |r| r.gpu.memory_gib, One("NVIDIA", "GPU D3D Memory Dedicated", MIB), 0.2),
        row("CPU fan", "rpm", |r| r.cpu_fan, One("Nuvoton", "CPU", 1.0), 30.0),
        row("Pump", "rpm", |r| r.pump, One("Nuvoton", "AIO Pump", 1.0), 180.0),
        row("GPU fan", "rpm", |r| r.gpu_fan, One("NVIDIA", "GPU Fan1", 1.0), 30.0),
    ]
}

impl Row {
    pub fn add(&mut self, ours: &Readings, all_theirs: &[Reading], steady: bool) {
        if steady || !self.steady_only {
            let theirs = self.theirs.find(all_theirs, self.unit);
            self.samples.extend((self.ours)(ours).map(|ours| (ours, theirs)));
        }
    }

    /// Ours alone when HWiNFO does not have the value, or is not running.
    fn line(&self) -> String {
        let mean_of = |values: Vec<f64>| mean(&values);
        let pairs: Vec<_> = self.samples.iter().filter_map(|(ours, theirs)| Some((*ours, (*theirs)?))).collect();
        let Some(theirs) = mean_of(pairs.iter().map(|pair| pair.1).collect()) else {
            return match mean_of(self.samples.iter().map(|sample| sample.0).collect()) {
                Some(ours) => {
                    format!("{:<22}{ours:>10.1}{:>10}{:>10}  {:<5}not compared", self.name, "-", "-", self.unit)
                }
                None => format!("{:<22}{:>10}{:>10}{:>10}  {:<5}no reading", self.name, "-", "-", "-", self.unit),
            };
        };
        let ours = mean_of(pairs.iter().map(|pair| pair.0).collect()).unwrap_or_default();
        let verdict = if (ours - theirs).abs() <= self.tolerance { "match" } else { "CHECK" };
        format!("{:<22}{ours:>10.1}{theirs:>10.1}{:>10.1}  {:<5}{verdict}", self.name, ours - theirs, self.unit)
    }
}

impl Theirs {
    fn find(&self, all: &[Reading], unit: &str) -> Option<f64> {
        match self {
            Theirs::One(sensor, label, factor) => all
                .iter()
                .find(|r| {
                    r.label == *label && r.sensor.contains(sensor) && r.unit.eq_ignore_ascii_case(their_unit(unit))
                })
                .map(|r| r.value * factor),
            Theirs::CoreClocks(combine) => {
                let clocks = all.iter().filter(|r| r.label.contains(" Clock (perf")).map(|r| r.value);
                combine(&clocks.collect::<Vec<_>>())
            }
        }
    }
}

/// Several HWiNFO values share a label, such as "CPU"; the unit tells them apart.
fn their_unit(ours: &str) -> &str {
    if ours == "GB" {
        "MB"
    } else {
        ours
    }
}

fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

fn largest(values: &[f64]) -> Option<f64> {
    values.iter().copied().reduce(f64::max)
}

pub fn table(rows: &[Row]) -> String {
    let mut out = format!("{:<22}{:>10}{:>10}{:>10}  {:<5}Result\n", "Average", "Ours", "HWiNFO", "Diff", "Unit");
    rows.iter().for_each(|row| {
        let _ = writeln!(out, "{}", row.line());
    });
    out
}
