pub mod cpu;
pub mod cpu_time;
pub mod input;
pub mod mem;
#[cfg(any(windows, test))]
pub mod xinput;

pub mod thread;
pub mod wait;
pub mod work_pool;

#[cfg_attr(
    any(windows, all(test, feature = "test-windows-waits")),
    path = "windows/clock.rs"
)]
#[cfg_attr(
    not(any(windows, all(test, feature = "test-windows-waits"))),
    path = "linux/clock.rs"
)]
pub mod clock;
#[cfg_attr(
    any(windows, all(test, feature = "test-windows-waits")),
    path = "windows/futex.rs"
)]
#[cfg_attr(
    not(any(windows, all(test, feature = "test-windows-waits"))),
    path = "linux/futex.rs"
)]
pub mod futex;

#[cfg(all(test, target_os = "linux", not(feature = "test-windows-waits")))]
#[path = "../../../tests/support/futex.rs"]
mod futex_test;

pub fn tid() -> u32 {
    #[cfg(windows)]
    // SAFETY: the OS returns the current thread's identifier without arguments.
    unsafe {
        windows_sys::Win32::System::Threading::GetCurrentThreadId()
    }
    #[cfg(target_os = "linux")]
    // SAFETY: gettid takes no arguments and cannot fail.
    unsafe {
        libc::syscall(libc::SYS_gettid) as u32
    }
}

/// When a wait or sleep ends: never, or at an absolute time on [`clock::monotonic`] or [`clock::wall`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deadline {
    Never,
    Monotonic(std::time::Duration),
    Realtime(std::time::Duration),
}

pub(crate) const MAX_WORDS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woke {
    /// A wake came.
    Woken,
    /// The word no longer held what was expected.
    Again,
    TimedOut,
    /// A signal ended the wait.
    Interrupted,
}

#[cfg(windows)]
#[path = "windows/window.rs"]
pub mod window;
