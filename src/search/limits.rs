//! When to stop searching.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// All limits are optional, the search stops at whichever comes first.
#[derive(Clone, Debug, Default)]
pub struct Limits {
    pub depth: Option<u8>,
    pub time: Option<Duration>,
    /// Lets another thread stop the search.
    pub stop: Arc<AtomicBool>,
}

impl Limits {
    pub fn depth(depth: u8) -> Self {
        Limits {
            depth: Some(depth),
            ..Limits::default()
        }
    }

    pub fn time(time: Duration) -> Self {
        Limits {
            time: Some(time),
            ..Limits::default()
        }
    }
}

/// What is left on our clock.
#[derive(Copy, Clone, Debug, Default)]
pub struct Clock {
    pub remaining: Duration,
    pub increment: Duration,
}

impl Clock {
    /// How long to think about the next move.
    pub fn time_for_move(self) -> Duration {
        let budget = self.remaining / 30 + self.increment / 2;
        // Never use a big part of the remaining time on one move, there may be delays as well.
        budget.min(self.remaining / 4)
    }
}

/// Keeps track of the limits during a search.
pub(super) struct Timer {
    deadline: Option<Instant>,
    stop: Arc<AtomicBool>,
    is_stopped: bool,
}

impl Timer {
    pub fn start(limits: &Limits) -> Self {
        Timer {
            // Without a deadline if it is too far away to represent.
            deadline: limits.time.and_then(|t| Instant::now().checked_add(t)),
            stop: limits.stop.clone(),
            is_stopped: false,
        }
    }

    /// Looks at the clock. This is relatively slow, so do not call it for every position.
    pub fn update(&mut self) {
        let is_too_late = self.deadline.is_some_and(|d| Instant::now() >= d);
        self.is_stopped |= is_too_late || self.stop.load(Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.is_stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_depends_on_the_clock() {
        let time_for_move = |remaining, increment| {
            let clock = Clock {
                remaining: Duration::from_millis(remaining),
                increment: Duration::from_millis(increment),
            };
            clock.time_for_move()
        };
        assert_eq!(time_for_move(60_000, 0), Duration::from_secs(2));
        assert_eq!(time_for_move(60_000, 2_000), Duration::from_secs(3));
        // A large increment must not make us lose on time.
        assert_eq!(time_for_move(1_000, 10_000), Duration::from_millis(250));
        assert_eq!(time_for_move(0, 0), Duration::ZERO);
    }
}
