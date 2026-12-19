//! CPU time consumed in kernel and user mode, excluding time spent asleep.
//! Clock granularity depends on the host. A successful sample can be zero.
use std::time::Duration;

#[derive(Clone, Copy)]
enum Scope {
    Thread,
    Process,
}

pub fn thread() -> Option<Duration> {
    sample(Scope::Thread)
}

pub fn process() -> Option<Duration> {
    sample(Scope::Process)
}

#[cfg(target_os = "linux")]
fn sample(scope: Scope) -> Option<Duration> {
    let clock = match scope {
        Scope::Thread => libc::CLOCK_THREAD_CPUTIME_ID,
        Scope::Process => libc::CLOCK_PROCESS_CPUTIME_ID,
    };
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: ts points to writable storage and clock is a CPU-time clock.
    let status = unsafe { libc::clock_gettime(clock, &mut ts) };
    (status == 0).then(|| Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32))
}

#[cfg(any(windows, test))]
fn duration(high: u32, low: u32) -> Duration {
    let ticks = (u64::from(high) << 32) | u64::from(low);
    Duration::new(ticks / 10_000_000, (ticks % 10_000_000) as u32 * 100)
}

#[cfg(windows)]
fn sample(scope: Scope) -> Option<Duration> {
    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::*};
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: both pseudo-handles refer to the calling context and all four
    // FILETIME outputs have distinct, live storage for the duration of the call.
    let ok = unsafe {
        match scope {
            Scope::Process => GetProcessTimes(
                GetCurrentProcess(),
                &mut created,
                &mut exited,
                &mut kernel,
                &mut user,
            ),
            Scope::Thread => GetThreadTimes(
                GetCurrentThread(),
                &mut created,
                &mut exited,
                &mut kernel,
                &mut user,
            ),
        }
    };
    (ok != 0).then(|| {
        duration(kernel.dwHighDateTime, kernel.dwLowDateTime)
            + duration(user.dwHighDateTime, user.dwLowDateTime)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_keeps_high_word_and_fractional_seconds() {
        assert_eq!(duration(0, 10_000_001), Duration::new(1, 100));
        assert_eq!(duration(1, 0), Duration::new(429, 496_729_600));
        assert_eq!(
            duration(u32::MAX, u32::MAX).as_nanos(),
            u128::from(u64::MAX) * 100
        );
    }

    #[test]
    fn native_cpu_times_are_available_and_monotonic() {
        let before = (thread().unwrap(), process().unwrap());
        for i in 0..10_000u64 {
            std::hint::black_box(i * i);
        }
        assert!(thread().unwrap() >= before.0);
        assert!(process().unwrap() >= before.1);
    }
}
