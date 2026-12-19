//! std::time::Instant uses QueryPerformanceCounter on Windows. Both steady
//! clocks use one origin so absolute deadlines can cross thread boundaries.
pub use crate::Deadline;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};

pub fn monotonic() -> Duration {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

pub fn monotonic_raw() -> Duration {
    monotonic()
}

pub fn wall() -> Duration {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
}

pub(super) fn remaining(deadline: Deadline) -> Duration {
    match deadline {
        Deadline::Never => Duration::from_secs(3600),
        Deadline::Monotonic(at) => at
            .saturating_sub(monotonic())
            .min(Duration::from_secs(3600)),
        // Recheck the wall clock periodically so clock corrections affect active waits.
        Deadline::Realtime(at) => at.saturating_sub(wall()).min(Duration::from_millis(100)),
    }
}

pub fn sleep_until(deadline: Deadline) {
    loop {
        let delay = remaining(deadline);
        if delay.is_zero() {
            return;
        }
        std::thread::sleep(delay);
    }
}

pub fn sleep(span: Duration) {
    sleep_until(Deadline::Monotonic(monotonic().saturating_add(span)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monotonic_deadlines_have_the_same_origin_across_threads() {
        let end = monotonic_raw() + Duration::from_millis(3);
        std::thread::spawn(move || sleep_until(Deadline::Monotonic(end)))
            .join()
            .unwrap();
        assert!(monotonic() >= end);
    }
}
