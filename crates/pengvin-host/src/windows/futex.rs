//! Process-private waits on one or several atomic words. A Windows
//! WaitOnAddress call alone cannot atomically wait on several addresses.
//! Registration and wake share a lock. A wake removes the entire registration
//! before signalling, so two changed words cannot both spend a wake on it.
pub(crate) use crate::MAX_WORDS;
pub use crate::Woke;
use crate::clock::{self, Deadline};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

struct Entry {
    signal: Arc<Condvar>,
    // Used for identity only. The caller keeps all words alive while queued.
    keys: Vec<usize>,
    #[cfg(test)]
    tid: u32,
}

static QUEUE: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());

pub(crate) fn supported() -> Result<(), String> {
    Ok(())
}

pub fn wait(word: &AtomicU32, expected: u32, deadline: Deadline) -> Woke {
    park(&[(word, expected)], deadline)
}

pub(crate) fn wait_any<'a>(
    count: usize,
    word: impl Fn(usize) -> (&'a AtomicU32, u32),
    until: Duration,
) -> Woke {
    assert!((1..=MAX_WORDS).contains(&count));
    let words: Vec<_> = (0..count).map(word).collect();
    park(&words, Deadline::Monotonic(until))
}

fn park(words: &[(&AtomicU32, u32)], deadline: Deadline) -> Woke {
    let signal = Arc::new(Condvar::new());
    let keys = words.iter().map(|(w, _)| w.as_ptr() as usize).collect();
    let mut queue = QUEUE.lock().unwrap();
    if words
        .iter()
        .any(|(word, expected)| word.load(Ordering::Acquire) != *expected)
    {
        return Woke::Again;
    }
    queue.push_back(Entry {
        keys,
        signal: signal.clone(),
        #[cfg(test)]
        tid: crate::tid(),
    });
    loop {
        let delay = clock::remaining(deadline);
        if delay.is_zero() {
            queue.retain(|e| !Arc::ptr_eq(&e.signal, &signal));
            return Woke::TimedOut;
        }
        queue = signal.wait_timeout(queue, delay).unwrap().0;
        if !queue.iter().any(|e| Arc::ptr_eq(&e.signal, &signal)) {
            return Woke::Woken;
        }
    }
}

/// Wake up to n distinct sleepers in registration order.
pub fn wake(word: &AtomicU32, n: u32) -> u32 {
    let key = word.as_ptr() as usize;
    let mut woke = 0;
    QUEUE.lock().unwrap().retain(|e| {
        if woke < n && e.keys.contains(&key) {
            woke += 1;
            e.signal.notify_one();
            return false;
        }
        true
    });
    woke
}

#[cfg(test)]
fn registered(tid: u32, matches: impl Fn(&[usize]) -> bool) {
    let end = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        if QUEUE
            .lock()
            .unwrap()
            .iter()
            .any(|e| e.tid == tid && matches(&e.keys))
        {
            return;
        }
        assert!(
            std::time::Instant::now() < end,
            "thread {tid} did not register"
        );
        std::thread::yield_now();
    }
}

#[cfg(test)]
pub(crate) fn asleep(tid: u32, word: &AtomicU32) {
    registered(tid, |keys| keys == [word.as_ptr() as usize]);
}
#[cfg(test)]
pub(crate) fn asleep_on_several(tid: u32) {
    registered(tid, |keys| keys.len() > 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_words_and_expired_deadlines_do_not_leave_waiters() {
        let word = AtomicU32::new(7);
        assert_eq!(wait(&word, 0, Deadline::Never), Woke::Again);
        for deadline in [
            Deadline::Realtime(clock::wall()),
            Deadline::Monotonic(clock::monotonic()),
        ] {
            assert_eq!(wait(&word, 7, deadline), Woke::TimedOut);
        }
        assert_eq!(wake(&word, u32::MAX), 0);
    }

    #[test]
    fn only_one_word_can_wake_a_multi_waiter() {
        let words = [AtomicU32::new(0), AtomicU32::new(0)];
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let child = scope.spawn(|| {
                tx.send(crate::tid()).unwrap();
                wait_any(
                    2,
                    |i| (&words[i], 0),
                    clock::monotonic() + Duration::from_secs(10),
                )
            });
            asleep_on_several(rx.recv().unwrap());
            assert_eq!(wake(&words[1], 0), 0);
            assert_eq!(wake(&words[0], 1), 1);
            assert_eq!(wake(&words[1], 1), 0);
            assert_eq!(child.join().unwrap(), Woke::Woken);
        });
    }
}
