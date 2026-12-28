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
}
