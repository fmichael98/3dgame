//! Time in steps, and numbers that cannot be out of range.

/// Simulation steps per second.
pub const TICK_RATE: u32 = 60;
/// Seconds per simulation step.
pub const DT: f32 = 1.0 / TICK_RATE as f32;

/// A length of time, in simulation steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Ticks(pub u32);

impl Ticks {
    /// No time at all.
    pub const ZERO: Self = Self(0);

    /// So many hundredths of a second, rounded down to whole steps.
    pub const fn from_centis(centis: u32) -> Self {
        Self(centis * TICK_RATE / 100)
    }

    /// One step less, or nothing when it is over.
    pub fn less_one(self) -> Option<Self> {
        match self.0 {
            0 | 1 => None,
            more => Some(Self(more - 1)),
        }
    }

    /// The same in seconds.
    pub fn seconds(self) -> f32 {
        // Divided, not multiplied by `DT`: a whole second is a whole number.
        self.0 as f32 / TICK_RATE as f32
    }
}

/// How far a control is pushed: always a number between −1 and 1.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Axis(f32);

impl Axis {
    /// The nearest value within the range; nonsense is no push at all.
    pub fn clamped(value: f32) -> Self {
        if value.is_finite() {
            Self(value.clamp(-1.0, 1.0))
        } else {
            Self(0.0)
        }
    }

    /// The number.
    pub fn get(self) -> f32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_runs_out_once() {
        assert_eq!(Ticks::from_centis(250), Ticks(150));
        assert_eq!(Ticks(2).less_one(), Some(Ticks(1)));
        assert_eq!(Ticks(1).less_one(), None);
        assert_eq!(Ticks(0).less_one(), None);
        assert_eq!(Ticks(90).seconds(), 1.5);
        assert_eq!(Ticks(3600).seconds(), 60.0);
    }

    #[test]
    fn a_control_is_never_pushed_too_far() {
        assert_eq!(Axis::clamped(3.0).get(), 1.0);
        assert_eq!(Axis::clamped(-3.0).get(), -1.0);
        assert_eq!(Axis::clamped(f32::NAN).get(), 0.0);
    }
}
