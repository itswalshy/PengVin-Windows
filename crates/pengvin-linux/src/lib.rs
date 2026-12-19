#![warn(clippy::undocumented_unsafe_blocks)]

pub mod cpu;
pub mod crash;
pub mod drm;
pub mod fault;
pub mod input;
pub mod mem;
pub mod net;
pub mod programs;
pub mod sys;
pub mod thread;
pub mod title;
pub mod watchpoint;

pub use pengvin_host::{clock, futex, wait, work_pool};

#[cfg(test)]
#[path = "../../../tests/support/futex.rs"]
mod futex_test;
