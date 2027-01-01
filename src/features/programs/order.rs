//! Which program comes first.

use super::{Row, Status};

impl Row {
    /// How much of the PC it takes. `all_memory` is what the PC has.
    fn cost(&self, all_memory: u64) -> f64 {
        self.memory as f64 / all_memory.max(1) as f64 + self.processor
    }

    /// Running ones first, then those that are paused, then those that are closed.
    fn group(&self) -> u8 {
        match self.status {
            Status::Paused => 1,
            Status::Closed { .. } | Status::ClosedForNow | Status::Ended => 2,
            _ => 0,
        }
    }
}

/// The most expensive first.
pub fn sort(rows: &mut [Row], all_memory: u64) {
    rows.sort_by(|a, b| {
        let by_cost = b.cost(all_memory).total_cmp(&a.cost(all_memory));
        a.group().cmp(&b.group()).then(by_cost).then_with(|| a.name.cmp(&b.name))
    });
}

/// Puts new rows below the old ones, and leaves one behind for whatever has ended. Nothing
/// may move while the user is about to press a button, or it would be the wrong one.
pub fn keep_places(before: &[Row], mut now: Vec<Row>) -> Vec<Row> {
    let mut stay = |old: &Row| match now.iter().position(|row| row.key == old.key) {
        Some(place) => now.remove(place),
        None => Row { status: Status::Ended, memory: 0, processor: 0.0, ..old.clone() },
    };
    let mut rows: Vec<_> = before.iter().map(&mut stay).collect();
    rows.append(&mut now);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::programs::{Use, Wish};

    fn row(name: &str, memory: u64, processor: f64, status: Status) -> Row {
        let (key, name) = (name.to_lowercase(), name.into());
        Row { key, name, memory, processor, status, wish: Wish::Keep, can_pause: true, can_close: true }
    }

    fn names(rows: &[Row]) -> String {
        rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn memory_and_processor_count_alike() {
        let idle = || Status::Runs(Use::Nothing);
        let mut rows = [
            row("Closed", 0, 0.0, Status::Closed { kept_off: true }),
            row("Small", 1, 0.0, idle()),
            row("Paused", 90, 0.0, Status::Paused),
            row("Large", 40, 0.0, idle()),
            row("Busy", 1, 0.5, Status::Runs(Use::Busy)),
        ];
        sort(&mut rows, 100);
        assert_eq!(names(&rows), "Busy Large Small Paused Closed");
    }

    #[test]
    fn nothing_moves_while_the_page_is_open() {
        let idle = || Status::Runs(Use::Nothing);
        let before = [row("A", 3, 0.0, idle()), row("B", 2, 0.0, idle()), row("C", 1, 0.0, idle())];
        let now = vec![row("New", 9, 0.9, idle()), row("C", 8, 0.0, idle()), row("A", 0, 0.0, Status::Paused)];
        let rows = keep_places(&before, now);
        assert_eq!(names(&rows), "A B C New");
        assert_eq!((&rows[0].status, &rows[1].status, rows[2].memory), (&Status::Paused, &Status::Ended, 8));
        assert_eq!(rows[1].memory, 0);
    }
}
