/// Something the widget can show. The names are also used in the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Cpu,
    Gpu,
    Fans,
    Memory,
    Power,
}

impl Reading {
    /// From top to bottom in the open panel.
    pub const ALL: [Reading; 5] = [Reading::Cpu, Reading::Gpu, Reading::Fans, Reading::Memory, Reading::Power];

    pub fn name(self) -> &'static str {
        match self {
            Reading::Cpu => "CPU",
            Reading::Gpu => "GPU",
            Reading::Fans => "Fans",
            Reading::Memory => "RAM",
            Reading::Power => "Power",
        }
    }
}

/// Which readings the user wants to see. Never empty, since an empty widget could
/// not be found or clicked again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown([bool; Reading::ALL.len()]);

impl Default for Shown {
    fn default() -> Self {
        Shown([true; Reading::ALL.len()])
    }
}

impl Shown {
    pub fn has(self, reading: Reading) -> bool {
        self.0[reading as usize]
    }

    /// The only one left, which has to stay.
    pub fn is_last(self, reading: Reading) -> bool {
        self.has(reading) && self.0.iter().filter(|&&on| on).count() == 1
    }

    #[must_use]
    pub fn toggled(mut self, reading: Reading) -> Self {
        if !self.is_last(reading) {
            self.0[reading as usize] ^= true;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_reading_stays() {
        let none = Reading::ALL.into_iter().fold(Shown::default(), Shown::toggled);
        assert!(none.is_last(Reading::Power));
        assert_eq!(none.toggled(Reading::Power), none);
        assert!(none.toggled(Reading::Cpu).toggled(Reading::Power).is_last(Reading::Cpu));
    }
}
