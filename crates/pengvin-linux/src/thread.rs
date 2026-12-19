pub mod collect;
pub mod unwind;

use std::ffi::CString;
use crate::sys;
pub use pengvin_host::thread::{
    Class, Info, NAME_MAX, NO_REGISTRATION, Registration, current_class,
    current_registration, forget_current, info, live, log_to, tid,
};

fn enter(class: Class, name: &str) -> Registration {
    set_name(name);
    pengvin_host::thread::enter(class, name, stack_bounds())
}

pub fn register_current(class: Class, name: &str) -> Result<Registration, String> {
    crate::fault::alternate_stack()?;
    Ok(enter(class, name))
}

/// The new thread's first call is [`crate::fault::alternate_stack`], and this waits for it: its
/// error is the spawn's, and the thread then ends without running `f`. It returns before the new
/// thread is in the registry: a caller that needs it there waits for the thread itself.
/// The thread starts on the process's CPUs, not on those its creator was confined to
/// ([`crate::cpu::unpin_current`]); one that belongs on fewer confines itself in `f`.
pub fn spawn<F, T>(
    class: Class,
    name: &str,
    stack: usize,
    f: F,
) -> std::io::Result<std::thread::JoinHandle<T>>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let mut builder = std::thread::Builder::new().name(name.to_string());
    if stack > 0 {
        builder = builder.stack_size(stack);
    }
    let registered = name.to_string();
    // Read here, in the parent: the new thread's own CPUs are its creator's.
    crate::cpu::host();
    let (ready, started) = std::sync::mpsc::sync_channel(1);
    let handle = builder.spawn(move || {
        if let Err(why) = crate::fault::alternate_stack() {
            let _ = ready.send(Err(why));
            // Nobody joins this thread: the spawn returns the error. `resume_unwind` ends it
            // without the panic hook and drops `f` on the way out.
            std::panic::resume_unwind(Box::new("no alternate signal stack"));
        }
        // Before `ready`, so what the caller sets on the thread afterwards stays. A refusal (a
        // cpuset that changed) leaves the creator's CPUs.
        let _ = crate::cpu::unpin_current();
        let _ = ready.send(Ok(()));
        let _registration = enter(class, &registered);
        f()
    })?;
    match started.recv() {
        Ok(Ok(())) => Ok(handle),
        Ok(Err(why)) => Err(std::io::Error::other(why)),
        Err(_) => Err(std::io::Error::other(
            "the new thread ended before its first call",
        )),
    }
}

fn get_tid_nice(tid: u32) -> i32 {
    sys::priority(tid).unwrap_or(0)
}

pub fn current_nice() -> i32 {
    get_tid_nice(tid())
}

/// On Linux `RLIMIT_NICE` is encoded as `ceiling = 20 - nice` for `rlim_cur >= 1`:
/// `1..=19` map to positive floors `19..=1`, `20` maps to `0`, and `21..=40` map to `-1..=-20`.
pub fn nice_floor() -> Option<i32> {
    let (cur, _) = sys::rlimit(libc::RLIMIT_NICE).ok().filter(|&(cur, _)| cur != 0)?;
    let cur = cur.min(40) as i32;
    Some((20 - cur).clamp(-20, 19))
}

/// Lowers the calling thread to `nice` (`setpriority` on its own tid): a higher nice value needs
/// no privilege, so the only refusal is a nice already above it, which keeps the lower one.
pub fn lower_current(nice: i32) -> i32 {
    let tid = tid();
    if get_tid_nice(tid) < nice {
        let _ = sys::set_priority(tid, nice);
    }
    get_tid_nice(tid)
}

/// Raises the calling thread toward `nice` (lower numeric nice value, e.g. `-5` for above-normal),
/// respecting the process's `RLIMIT_NICE` / `CAP_SYS_NICE`. If `target` is refused with `EACCES`
/// or `EPERM` and `nice_floor()` permits a partial raise below the current nice, retries at that
/// floor so partial `RLIMIT_NICE` grants are still used. Returns `(raised_or_met, nice_after)`:
/// `true` if the thread is already at or above `nice` or `setpriority` succeeded (fully or to the
/// `RLIMIT_NICE` floor), and `false` if the kernel refused any raise. Never lowers priority.
pub fn raise_current(nice: i32) -> (bool, i32) {
    let target = nice.clamp(-20, 19);
    let tid = tid();
    let now = get_tid_nice(tid);
    if now <= target {
        return (true, now);
    }
    let ok = match sys::set_priority(tid, target) {
        Ok(()) => true,
        Err(error)
            if matches!(error.raw_os_error(), Some(libc::EACCES | libc::EPERM))
                && let Some(floor) = nice_floor()
                && floor > target
                && floor < now =>
        {
            sys::set_priority(tid, floor).is_ok()
        }
        Err(_) => false,
    };
    (ok, get_tid_nice(tid))
}

/// Sets the calling thread's timer slack (`PR_SET_TIMERSLACK`, inherited by child threads) to `ns`
/// nanoseconds (must be non-zero; `0` would reset to default) and returns the resulting slack in
pub fn set_timer_slack_ns(ns: u64) -> Option<u64> {
    if ns == 0 {
        return None;
    }
    sys::set_timer_slack(ns).ok()?;
    sys::timer_slack().ok()
}

/// Sets the class of a registered thread that runs title code to the Windows `priority` the title
/// gave it (`SetThreadPriority`), under the slot's generation like any write, only while the slot
/// still holds `registration` ([`current_registration`] on the thread when its handle was made):
/// a handle to a thread that has exited never reaches a later thread the kernel gave its tid.
/// Another class has no priority, and a tid that is not registered is left alone.
pub fn set_title_priority(tid: u32, registration: u64, priority: i32) {
    pengvin_host::thread::update_title_priority(tid, registration, priority, |was| {
        if (was == TIME_CRITICAL) != (priority == TIME_CRITICAL) {
            let slice = if priority == TIME_CRITICAL {
                LATENCY_SLICE_NS
            } else {
                0
            };
            let _ = sys::set_fair_slice(tid, slice);
        }
    });
}

const TIME_CRITICAL: i32 = 15;

const LATENCY_SLICE_NS: u64 = 500_000;

pub fn prefer_latency() {
    let _ = sys::set_fair_slice(tid(), LATENCY_SLICE_NS);
}

fn set_name(name: &str) {
    let mut short = name.as_bytes()[..name.len().min(15)].to_vec();
    for byte in &mut short {
        if *byte == 0 {
            *byte = b'_';
        }
    }
    if let Ok(c) = CString::new(short) {
        let _ = sys::set_thread_name(&c);
    }
}

fn stack_bounds() -> (usize, usize) {
    match sys::stack() {
        Ok(stack) if stack.start != 0 => (stack.start, stack.end),
        _ => (0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn a_spawned_thread_runs_on_a_guarded_alternate_stack() {
        let guard_of_current = || {
            // SAFETY: a null stack asks for the current one, written into `now`.
            let mut now: libc::stack_t = unsafe { std::mem::zeroed() };
            // SAFETY: as above.
            assert_eq!(unsafe { libc::sigaltstack(std::ptr::null(), &mut now) }, 0);
            let below = now.ss_sp as usize - crate::mem::page_size();
            let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
            let guard = maps.lines().find_map(|map| {
                let mut fields = map.split_whitespace();
                let (low, high) = fields.next()?.split_once('-')?;
                let low = usize::from_str_radix(low, 16).ok()?;
                let high = usize::from_str_radix(high, 16).ok()?;
                (low..high)
                    .contains(&below)
                    .then(|| fields.next().unwrap_or("").to_string())
            });
            (now.ss_flags, now.ss_size, guard)
        };
        let (flags, size, guard) = spawn(Class::Io, "alt test", 0, guard_of_current)
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(
            flags & libc::SS_DISABLE,
            0,
            "no alternate stack is installed"
        );
        assert!(size >= crate::fault::ALTERNATE_STACK, "{size} bytes");
        assert_eq!(
            guard.as_deref(),
            Some("---p"),
            "the page under the alternate stack"
        );
    }

}
