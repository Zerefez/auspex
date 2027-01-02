use crate::design_system::Tone;

/// How far a value must fall below a limit before the colour changes back. Without
/// it, a value resting on a limit would flicker between two colours.
const SLACK: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub warm: f64,
    pub hot: f64,
}

impl Limits {
    /// For a chip that starts to slow itself down at `max`.
    pub fn of_chip(max: f64) -> Self {
        Limits { warm: max - 19.0, hot: max - 6.0 }
    }

    pub fn judge(&self, before: Tone, value: Option<f64>) -> Tone {
        let Some(value) = value else { return Tone::Cool };
        let reached = |tone, limit: f64| value >= if before >= tone { limit - SLACK } else { limit };
        if reached(Tone::Hot, self.hot) {
            Tone::Hot
        } else if reached(Tone::Warm, self.warm) {
            Tone::Warm
        } else {
            Tone::Cool
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chip_that_may_get_hotter_warns_later() {
        assert_eq!(Limits::of_chip(95.0), Limits { warm: 76.0, hot: 89.0 });
        let intel = Limits::of_chip(100.0);
        assert_eq!(
            [80.0, 90.0, 94.0].map(|now| intel.judge(Tone::Cool, Some(now))),
            [Tone::Cool, Tone::Warm, Tone::Hot]
        );
    }

    #[test]
    fn tone_follows_the_limits_without_flicker() {
        let limits = Limits { warm: 76.0, hot: 89.0 };
        let steps = [
            (75.9, Tone::Cool),
            (76.0, Tone::Warm),
            (74.5, Tone::Warm),
            (73.9, Tone::Cool),
            (95.0, Tone::Hot),
            (87.5, Tone::Hot),
            (86.9, Tone::Warm),
        ];
        let mut tone = Tone::Cool;
        for (value, expected) in steps {
            tone = limits.judge(tone, Some(value));
            assert_eq!(tone, expected, "at {value}");
        }
        assert_eq!(limits.judge(Tone::Hot, None), Tone::Cool);
    }
}
