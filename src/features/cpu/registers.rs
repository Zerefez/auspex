//! Turns raw Ryzen register values into numbers.
//!
//! Layouts follow AMD's manuals, the Linux k10temp driver and LibreHardwareMonitor.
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

/// The clock a Zen 5 core asks for. Idle cores run at a divided clock. These are the
/// same steps as HWiNFO's "Core N Clock".
pub fn requested_megahertz(raw: u64) -> Option<f64> {
    let divider = ((raw >> 38) & 0x3).max(1);
    let megahertz = (raw & 0xFFF) as f64 * 5.0 / divider as f64;
    (100.0..8000.0).contains(&megahertz).then_some(megahertz)
}

/// (family, model) from CPUID leaf 1.
pub fn family_model(eax: u32) -> (u32, u32) {
    let (family, model) = ((eax >> 8) & 0xF, (eax >> 4) & 0xF);
    if family == 0xF {
        (family + ((eax >> 20) & 0xFF), ((eax >> 12) & 0xF0) | model)
    } else {
        (family, model)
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
    fn power_survives_the_counter_wrapping() {
        let unit = energy_unit(16 << 8);
        let before = u32::MAX - 99;
        let after = before.wrapping_add(100 * 65536);
        assert!((watts(before, after, unit, 1.0).unwrap() - 100.0).abs() < 1e-9);
        assert_eq!(watts(0, 1, unit, 0.0), None);
    }

    #[test]
    fn clocks_match_values_seen_in_hwinfo() {
        assert_eq!(requested_megahertz(0x40_002a_4415), Some(5225.0));
        assert_eq!(requested_megahertz(0x80_006a_4415), Some(2612.5));
        assert_eq!(requested_megahertz(0x80_0067_43ed), Some(2512.5));
        assert_eq!(requested_megahertz(0), None);
    }

    #[test]
    fn ryzen_9800x3d_is_recognised() {
        assert_eq!(family_model(0x00B4_0F40), (0x1A, 0x44));
        assert_eq!(chiplet_address(0x1A, 0x44), Some(0x59B08));
    }
}
