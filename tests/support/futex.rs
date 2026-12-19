use std::{thread, time::Duration};
/// Watches `/proc` until thread `tid` is in system call `nr`: no event says a thread went to sleep.
pub fn in_syscall(tid: u32, nr: libc::c_long, first: Option<usize>) {
    let until = std::time::Instant::now() + Duration::from_secs(5);
    let path = format!("/proc/self/task/{tid}/syscall");
    let nr = nr.to_string();
    let first = first.map(|at| format!("{at:#x}"));
    loop {
        let call = std::fs::read_to_string(&path).unwrap_or_default();
        let mut fields = call.split(' ');
        if fields.next() == Some(nr.as_str())
            && first.as_deref().is_none_or(|at| fields.next() == Some(at))
        {
            return;
        }
        assert!(
            std::time::Instant::now() < until,
            "thread {tid} never slept in system call {nr}"
        );
        thread::yield_now();
    }
}
