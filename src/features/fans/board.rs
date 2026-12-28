//! Which header does what. Boards wire the same sensor chip differently.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Header {
    Cpu,
    Pump,
    Chassis,
    ExtraFlow,
}

const STRIX_B850_I: &[(usize, Header)] =
    &[(0, Header::Chassis), (1, Header::Cpu), (5, Header::ExtraFlow), (6, Header::Pump)];

/// Second place is the CPU fan on nearly every board.
const UNKNOWN: &[(usize, Header)] = &[(1, Header::Cpu)];

fn headers(board: &str) -> &'static [(usize, Header)] {
    match board {
        "ROG STRIX B850-I GAMING WIFI" => STRIX_B850_I,
        _ => UNKNOWN,
    }
}

pub fn index_of(board: &str, header: Header) -> Option<usize> {
    headers(board).iter().find(|(_, h)| *h == header).map(|(index, _)| *index)
}

/// Some pumps send three pulses where a fan sends one, which reads as three times
/// the speed. No cooler's pump really turns this fast.
pub fn pump_rpm(reported: f64) -> f64 {
    const IMPOSSIBLE: f64 = 6000.0;
    if reported > IMPOSSIBLE {
        reported / 3.0
    } else {
        reported
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_places() {
        let board = "ROG STRIX B850-I GAMING WIFI";
        assert_eq!(index_of(board, Header::Pump), Some(6));
        assert_eq!(index_of("something else", Header::Cpu), Some(1));
        assert_eq!(index_of("something else", Header::Pump), None);
    }

    #[test]
    fn triple_pulses_are_corrected() {
        assert_eq!(pump_rpm(8727.0), 2909.0);
        assert_eq!(pump_rpm(2900.0), 2900.0);
    }
}
