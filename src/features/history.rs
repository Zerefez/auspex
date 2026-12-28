use crate::design_system::components::Sample;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const KEEP: Duration = Duration::from_secs(60);

/// The last minute of one temperature.
#[derive(Default)]
pub struct History(VecDeque<(Instant, f32)>);

impl History {
    pub fn record(&mut self, now: Instant, celsius: Option<f64>) -> Vec<Sample> {
        self.0.extend(celsius.map(|c| (now, c as f32)));
        while self.0.front().is_some_and(|(at, _)| now.duration_since(*at) > KEEP) {
            self.0.pop_front();
        }
        self.0.iter().map(|&(at, celsius)| Sample { age: (now - at).as_secs_f32(), celsius }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_one_minute_and_skips_failed_reads() {
        let mut history = History::default();
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        history.record(at(0), Some(50.0));
        history.record(at(30), None);
        assert_eq!(history.record(at(59), Some(60.0)).len(), 2);
        let last = history.record(at(61), Some(61.0));
        assert_eq!(last.iter().map(|s| s.age).collect::<Vec<_>>(), [2.0, 0.0]);
    }
}
