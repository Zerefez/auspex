//! Turns fan counter registers into rpm. `None` means the value cannot be real.

const PULSE_RATE: f64 = 1_350_000.0;

/// Nuvoton NCT677x and NCT679x: a 13-bit count of the time between pulses.
pub fn nuvoton_count(high: u8, low: u8) -> Option<f64> {
    match (u32::from(high) << 5) | u32::from(low & 0x1F) {
        0x1FFF.. => Some(0.0),
        count @ 0x15.. => Some(PULSE_RATE / f64::from(count)),
        _ => None,
    }
}

/// Nuvoton NCT668x stores the speed itself.
pub fn nuvoton_speed(high: u8, low: u8) -> Option<f64> {
    match u16::from_be_bytes([high, low]) {
        rpm @ 0..=15_000 => Some(f64::from(rpm)),
        0xFFF8.. => Some(0.0),
        _ => None,
    }
}

/// ITE: a 16-bit count, at half the rate.
pub fn ite_count(high: u8, low: u8) -> Option<f64> {
    match u16::from_be_bytes([high, low]) {
        0xFFFF => Some(0.0),
        count @ 0x40.. => Some(PULSE_RATE / (f64::from(count) * 2.0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds() {
        assert!((nuvoton_count(35, 5).unwrap() - 1200.0).abs() < 1e-6);
        assert_eq!(nuvoton_count(0xFF, 0x1F), Some(0.0));
        assert_eq!(nuvoton_count(0, 5), None);
        assert_eq!(nuvoton_speed(0x04, 0xB0), Some(1200.0));
        assert_eq!(nuvoton_speed(0xFF, 0xFF), Some(0.0));
        assert!((ite_count(0x01, 0xF4).unwrap() - 1350.0).abs() < 1e-6);
        assert_eq!(ite_count(0xFF, 0xFF), Some(0.0));
        assert_eq!(ite_count(0, 5), None);
    }
}
