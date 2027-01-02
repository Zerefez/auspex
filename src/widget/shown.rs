/// Something the widget can show. The names are also used in the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Cpu,
    Gpu,
    /// Only on a PC that also has a separate card.
    BuiltInGpu,
    Fans,
    Memory,
    Power,
}

impl Reading {
    /// From top to bottom, in the open panel and in the strip.
    pub const ALL: [Reading; 6] =
        [Reading::Cpu, Reading::Gpu, Reading::BuiltInGpu, Reading::Fans, Reading::Memory, Reading::Power];

    pub fn name(self) -> &'static str {
        match self {
            Reading::Cpu => "CPU",
            Reading::Gpu => "GPU",
            Reading::BuiltInGpu => "iGPU",
            Reading::Fans => "Fans",
            Reading::Memory => "RAM",
            Reading::Power => "Power",
        }
    }

    /// Whether it is shown until the user says otherwise.
    pub fn by_default(self) -> bool {
        self != Reading::BuiltInGpu
    }
}

/// Which readings the user wants to see. At least one that every PC has, since an empty
/// widget could not be found or clicked again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown([bool; Reading::ALL.len()]);

impl Default for Shown {
    fn default() -> Self {
        Shown(Reading::ALL.map(Reading::by_default))
    }
}

impl Shown {
    pub fn has(self, reading: Reading) -> bool {
        self.0[reading as usize]
    }

    /// The only one left that every PC has, which has to stay.
    pub fn is_last(self, reading: Reading) -> bool {
        let everywhere = |r: &Reading| *r != Reading::BuiltInGpu;
        let on = Reading::ALL.into_iter().filter(everywhere).filter(|r| self.has(*r)).count();
        everywhere(&reading) && self.has(reading) && on == 1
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
        assert!(none.has(Reading::BuiltInGpu), "it is off at first");
        assert!(none.is_last(Reading::Power));
        assert_eq!(none.toggled(Reading::Power), none);
        assert!(none.toggled(Reading::Cpu).toggled(Reading::Power).is_last(Reading::Cpu));
    }

    #[test]
    fn built_in_graphics_can_always_be_switched() {
        let only_cpu = Shown(Reading::ALL.map(|r| r == Reading::Cpu));
        let both = only_cpu.toggled(Reading::BuiltInGpu);
        assert!(both.has(Reading::BuiltInGpu) && both.is_last(Reading::Cpu));
        assert_eq!(both.toggled(Reading::BuiltInGpu), only_cpu);
    }
}
