//! Turns raw register values of Ryzen and Intel chips into numbers.
//!
//! Layouts follow the manuals of AMD and Intel, the Linux k10temp driver and LibreHardwareMonitor.
//! A value that cannot be real becomes `None`, so it is shown as missing.

fn plausible(celsius: f64) -> Option<f64> {
    (-20.0..=130.0).contains(&celsius).then_some(celsius)
}

/// CPU (Tctl/Tdie), in steps of 0.125 °C.
pub fn package_celsius(raw: u32) -> Option<f64> {
    const RANGE_SELECT: u32 = 0x0008_0000;
    const TJ_SELECT: u32 = 0x0003_0000;
    if raw == 0 || raw == u32::MAX {
        return None;
    }
    let celsius = f64::from(raw >> 21) * 0.125;
    let shifted = raw & RANGE_SELECT != 0 || raw & TJ_SELECT == TJ_SELECT;
    plausible(if shifted { celsius - 49.0 } else { celsius })
}

/// One chiplet's temperature. A flag says whether the chiplet exists.
pub fn chiplet_celsius(raw: u32) -> Option<f64> {
    const EXISTS: u32 = 0x800;
    if raw == u32::MAX || raw & EXISTS == 0 {
        return None;
    }
    plausible(f64::from(raw & 0x7FF) * 0.125 - 49.0)
}

/// Joules per step of the energy counter.
pub fn energy_unit(raw: u64) -> f64 {
    0.5f64.powi(((raw >> 8) & 0x1F) as i32)
}

/// Average watts between two samples of the energy counter, which wraps around.
pub fn watts(before: u32, after: u32, joules_per_step: f64, seconds: f64) -> Option<f64> {
    const SHORTEST: f64 = 0.05;
    let watts = f64::from(after.wrapping_sub(before)) * joules_per_step / seconds;
    (seconds >= SHORTEST && watts < 1000.0).then_some(watts)
}

/// An Intel chip counts down from its highest temperature, in steps of 1 °C.
pub fn intel_celsius(raw: u64, max_celsius: f64) -> Option<f64> {
    (raw != 0).then_some(max_celsius - ((raw >> 16) & 0x7F) as f64).and_then(plausible)
}

/// Where an Intel chip starts to slow itself down.
pub fn intel_max_celsius(raw: u64) -> Option<f64> {
    Some(((raw >> 16) & 0xFF) as f64).filter(|celsius| (60.0..=120.0).contains(celsius))
}

/// How an Intel chip tells the temperature of its graphics, from volume 2 of its datasheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsTemperature {
    /// `PP1_TEMPERATURE`, in degrees.
    Plain,
    /// `THERM_STATUS_GT`, which counts down from the highest temperature of the chip.
    BelowMax,
}

impl GraphicsTemperature {
    /// Only chips where Intel documents it, since another one may keep anything there.
    pub fn of(model: u32) -> Option<Self> {
        match model {
            // 7th to 10th generation, up to Comet Lake.
            0x8E | 0x9E | 0xA5 | 0xA6 => Some(GraphicsTemperature::Plain),
            // 11th generation: Tiger Lake and Rocket Lake.
            0x8C | 0x8D | 0xA7 => Some(GraphicsTemperature::BelowMax),
            // 12th to 14th generation: Alder Lake and Raptor Lake.
            0x97 | 0x9A | 0xB7 | 0xBA | 0xBF => Some(GraphicsTemperature::BelowMax),
            // Core Ultra: Meteor Lake, Arrow Lake and Lunar Lake.
            0xAA | 0xC6 | 0xBD => Some(GraphicsTemperature::BelowMax),
            _ => None,
        }
    }

    pub fn address(self) -> u64 {
        match self {
            GraphicsTemperature::Plain => 0x5980,
            GraphicsTemperature::BelowMax => 0x59C0,
        }
    }

    pub fn celsius(self, raw: u32, max_celsius: f64) -> Option<f64> {
        const IS_VALID: u32 = 1 << 31;
        if raw == u32::MAX {
            return None;
        }
        match self {
            GraphicsTemperature::Plain => Some(f64::from(raw & 0xFF)).filter(|celsius| *celsius > 0.0),
            GraphicsTemperature::BelowMax => {
                (raw & IS_VALID != 0).then_some(max_celsius - f64::from((raw >> 16) & 0xFF))
            }
        }
        .and_then(plausible)
    }
}

/// The clock an Intel core runs at, in steps of 100 MHz.
pub fn intel_megahertz(raw: u64) -> Option<f64> {
    Some(((raw >> 8) & 0xFF) as f64 * 100.0).filter(|megahertz| (100.0..8000.0).contains(megahertz))
}

pub const ZEN_5: u32 = 0x1A;

/// The clock a core asks for. On Zen 5 idle cores run at a divided clock. These are
/// the same steps as HWiNFO's "Core N Clock". Zen 1 to 4 store it in another way.
pub fn requested_megahertz(family: u32, raw: u64) -> Option<f64> {
    let megahertz = if family == ZEN_5 {
        let divider = ((raw >> 38) & 0x3).max(1);
        (raw & 0xFFF) as f64 * 5.0 / divider as f64
    } else {
        // A divider of zero means off, and the infinite result is rejected below.
        let divider = (raw >> 8) & 0x3F;
        (raw & 0xFF) as f64 * 200.0 / divider as f64
    };
    (100.0..8000.0).contains(&megahertz).then_some(megahertz)
}

/// (family, model) from CPUID leaf 1.
pub fn family_model(eax: u32) -> (u32, u32) {
    let (family, model) = ((eax >> 8) & 0xF, (eax >> 4) & 0xF);
    let long_model = ((eax >> 12) & 0xF0) | model;
    match family {
        0xF => (family + ((eax >> 20) & 0xFF), long_model),
        0x6 => (family, long_model),
        _ => (family, model),
    }
}

/// Where the first chiplet's temperature is, on desktop Ryzen parts.
pub fn chiplet_address(family: u32, model: u32) -> Option<u64> {
    match (family, model) {
        (0x17, 0x71) | (0x19, 0x20..=0x2F) => Some(0x59954),
        (0x19, 0x60..=0x6F) | (0x1A, 0x40..=0x4F) => Some(0x59B08),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperatures() {
        assert_eq!(package_celsius(520 << 21), Some(65.0));
        assert_eq!(package_celsius((912 << 21) | (1 << 19)), Some(65.0));
        assert_eq!(package_celsius((912 << 21) | (3 << 16)), Some(65.0));
        assert_eq!(package_celsius(0), None);
        assert_eq!(package_celsius(u32::MAX), None);
        assert_eq!(chiplet_celsius(0x800 | 896), Some(63.0));
        assert_eq!(chiplet_celsius(896), None);
    }

    #[test]
    fn intel_values() {
        let max = intel_max_celsius(0x0064_0000).unwrap();
        assert_eq!(max, 100.0);
        assert_eq!(intel_celsius(0x8837_0000, max), Some(45.0));
        assert_eq!(intel_celsius(0x8800_0000, max), Some(100.0));
        assert_eq!(intel_celsius(0, max), None);
        assert_eq!(intel_max_celsius(0), None);
        assert_eq!(intel_megahertz(0x1F2A_0000_3500), Some(5300.0));
        assert_eq!(intel_megahertz(0), None);
    }

    #[test]
    fn graphics_in_an_intel_chip_have_their_own_temperature() {
        use GraphicsTemperature::*;
        assert_eq!(BelowMax.celsius(0x8829_0000, 100.0), Some(59.0));
        assert_eq!(BelowMax.celsius(0x0829_0000, 100.0), None, "the chip says it is not valid");
        assert_eq!(BelowMax.celsius(0x0800_0000, 100.0), None, "what it holds before the first value");
        assert_eq!(BelowMax.celsius(u32::MAX, 100.0), None);
        assert_eq!(Plain.celsius(0x2F, 100.0), Some(47.0));
        assert_eq!(Plain.celsius(0, 100.0), None);
        assert_eq!(Plain.celsius(u32::MAX, 100.0), None);
    }

    #[test]
    fn an_intel_chip_is_known_by_its_whole_model() {
        let of = |eax| GraphicsTemperature::of(family_model(eax).1);
        assert_eq!(family_model(0x0008_06D1), (0x6, 0x8D), "Core i9-11900H");
        assert_eq!(of(0x0008_06D1), Some(GraphicsTemperature::BelowMax));
        assert_eq!(of(0x0009_06ED), Some(GraphicsTemperature::Plain), "Core i9-9900K");
        assert_eq!(of(0x0003_06C3), None, "Core i7-4770K, for which nothing is documented");
    }

    #[test]
    fn power_survives_the_counter_wrapping() {
        let unit = energy_unit(16 << 8);
        let before = u32::MAX - 99;
        let after = before.wrapping_add(100 * 65536);
        assert!((watts(before, after, unit, 1.0).unwrap() - 100.0).abs() < 1e-9);
        assert_eq!(watts(0, 1, unit, 0.0), None);
    }

    #[test]
    fn clocks_match_values_seen_in_hwinfo() {
        assert_eq!(requested_megahertz(ZEN_5, 0x40_002a_4415), Some(5225.0));
        assert_eq!(requested_megahertz(ZEN_5, 0x80_006a_4415), Some(2612.5));
        assert_eq!(requested_megahertz(ZEN_5, 0x80_0067_43ed), Some(2512.5));
        assert_eq!(requested_megahertz(ZEN_5, 0), None);
    }

    #[test]
    fn older_ryzens_store_the_clock_in_another_way() {
        for zen_1_to_4 in [0x17, 0x19] {
            assert_eq!(requested_megahertz(zen_1_to_4, 0x0012_0890), Some(3600.0));
            assert_eq!(requested_megahertz(zen_1_to_4, 0x0012_0A8C), Some(2800.0));
            assert_eq!(requested_megahertz(zen_1_to_4, 0x0012_10A8), Some(2100.0));
            assert_eq!(requested_megahertz(zen_1_to_4, 0x90), None);
            assert_eq!(requested_megahertz(zen_1_to_4, 0), None);
        }
    }

    #[test]
    fn ryzen_9800x3d_is_recognised() {
        assert_eq!(family_model(0x00B4_0F40), (0x1A, 0x44));
        assert_eq!(chiplet_address(0x1A, 0x44), Some(0x59B08));
    }
}
