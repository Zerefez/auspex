//! Reads fan speeds from the drivers of the motherboard. It never sets a fan speed.

use super::board::{index_of, Header};
use super::BoardFans;
use crate::platform::{sysfs, Hwmon};
use std::path::PathBuf;

/// The chips that desktop boards have, whose headers only have numbers.
const BOARD_CHIPS: [&str; 4] = ["nct", "it8", "w83", "f71"];

/// The first fan of these laptops cools the CPU.
const LAPTOPS: [&str; 2] = ["thinkpad", "dell_smm"];

pub struct FanMonitor {
    cpu: Option<PathBuf>,
    pump: Option<PathBuf>,
}

impl FanMonitor {
    pub fn open() -> Self {
        let board = sysfs::text("/sys/class/dmi/id/board_name").unwrap_or_default();
        FanMonitor::new(&Hwmon::all(), &board)
    }

    fn new(chips: &[Hwmon], board: &str) -> Self {
        FanMonitor {
            cpu: labelled(chips, &["cpu", "processor"])
                .or_else(|| numbered(chips, board, Header::Cpu))
                .or_else(|| first_of_laptop(chips)),
            pump: labelled(chips, &["pump", "aio"]).or_else(|| numbered(chips, board, Header::Pump)),
        }
    }

    pub fn works(&self) -> bool {
        self.cpu.is_some() || self.pump.is_some()
    }

    /// In rpm. 0 means stopped or empty.
    pub fn read(&self) -> BoardFans {
        let speed = |file: &Option<PathBuf>| sysfs::number(file.as_ref()?);
        BoardFans { cpu: speed(&self.cpu), pump: speed(&self.pump), ..Default::default() }
    }
}

fn labelled(chips: &[Hwmon], names: &[&str]) -> Option<PathBuf> {
    /// A second header for the same cooler, which is mostly empty.
    const OPTIONAL: &str = "opt";
    let fits = |label: &str| {
        let label = label.to_lowercase();
        names.iter().any(|name| label.contains(name)) && !label.contains(OPTIONAL)
    };
    chips.iter().find_map(|chip| Some(input(chip, chip.labelled("fan", fits)?)))
}

/// The drivers count from 1, and in the same order as the chip.
fn numbered(chips: &[Hwmon], board: &str, header: Header) -> Option<PathBuf> {
    let number = index_of(board, header)? as u32 + 1;
    let is_on_board = |chip: &&Hwmon| BOARD_CHIPS.iter().any(|name| chip.name().starts_with(name));
    let chip = chips.iter().filter(is_on_board).find(|chip| chip.numbers("fan").contains(&number))?;
    Some(input(chip, number))
}

fn first_of_laptop(chips: &[Hwmon]) -> Option<PathBuf> {
    let chip = chips.iter().find(|chip| LAPTOPS.contains(&chip.name()))?;
    Some(input(chip, *chip.numbers("fan").first()?))
}

fn input(chip: &Hwmon, number: u32) -> PathBuf {
    chip.file(&format!("fan{number}_input"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sysfs::Sample;

    fn fans(files: &[(&str, &str)], board: &str) -> (Option<f64>, Option<f64>) {
        let sample = Sample::new(files);
        let fans = FanMonitor::new(&Hwmon::all_in(sample.path()), board).read();
        (fans.cpu, fans.pump)
    }

    #[test]
    fn a_known_board_has_a_cpu_fan_and_a_pump() {
        let chip = [
            ("hwmon4/name", "nct6799"),
            ("hwmon4/fan1_input", "0"),
            ("hwmon4/fan2_input", "604"),
            ("hwmon4/fan7_input", "8710"),
            ("hwmon2/name", "amdgpu"),
            ("hwmon2/fan1_input", "1200"),
        ];
        assert_eq!(fans(&chip, "ROG STRIX B850-I GAMING WIFI"), (Some(604.0), Some(8710.0)));
        assert_eq!(fans(&chip, "something else"), (Some(604.0), None));
    }

    #[test]
    fn a_label_says_more_than_a_number() {
        let files = [
            ("hwmon1/name", "nct6798"),
            ("hwmon1/fan2_input", "900"),
            ("hwmon5/name", "asusec"),
            ("hwmon5/fan1_label", "CPU_Opt"),
            ("hwmon5/fan1_input", "0"),
            ("hwmon5/fan2_label", "AIO_PUMP"),
            ("hwmon5/fan2_input", "3100"),
            ("hwmon6/name", "dell_smm"),
            ("hwmon6/fan1_label", "Processor Fan"),
            ("hwmon6/fan1_input", "2400"),
        ];
        assert_eq!(fans(&files, ""), (Some(2400.0), Some(3100.0)));
    }

    #[test]
    fn other_fans_are_not_that_of_the_cpu() {
        assert_eq!(fans(&[("hwmon0/name", "corsairpsu"), ("hwmon0/fan1_input", "800")], ""), (None, None));
        assert_eq!(fans(&[("hwmon0/name", "thinkpad"), ("hwmon0/fan1_input", "2900")], ""), (Some(2900.0), None));
    }
}
