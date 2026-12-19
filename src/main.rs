#![cfg_attr(windows, windows_subsystem = "windows")]
use pengvin_inspector::*;
#[cfg(windows)]
fn hardware() -> String {
    let cpu = std::thread::available_parallelism().map_or(0, |n| n.get());
    let avx = std::is_x86_feature_detected!("avx2");
    let address = dialog::address_report();
    format!(
        "{cpu} logical processors available   /   AVX2: {avx}\n{address}\n\n{}",
        gpu::report().unwrap_or_else(|e| e)
    )
}
#[cfg(not(windows))]
fn main() -> Result<(), String> {
    if let Some(path) = std::env::args_os().nth(1) {
        println!(
            "{}",
            describe_pe(&std::fs::read(path).map_err(|e| e.to_string())?)?
        );
    } else {
        println!("{}", gpu::report()?)
    }
    Ok(())
}
#[cfg(windows)]
mod dialog;
#[cfg(windows)]
fn main() {
    dialog::run()
}
