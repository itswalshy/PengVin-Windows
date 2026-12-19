//! Read a local AMD64 image once, then measure parsing without disk I/O.
use std::{hint::black_box, time::Instant};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Pass the Inspector executable path")?;
    let data = std::fs::read(path)?;
    let parse = || pengvin_pe::ImageInfo::parse(black_box(&data));
    let reference = parse()?;
    for _ in 0..100 {
        black_box(parse()?);
    }
    let mut ns = Vec::with_capacity(1000);
    for _ in 0..1000 {
        let start = Instant::now();
        let image = black_box(parse()?);
        ns.push(start.elapsed().as_nanos());
        assert_eq!(image.import_count(), reference.import_count());
    }
    ns.sort_unstable();
    println!(
        "{} bytes, {} imports, 100 warmups, 1000 in-memory parses, median {} ns, p99 {} ns",
        data.len(),
        reference.import_count(),
        (ns[499] + ns[500]) / 2,
        ns[989]
    );
    Ok(())
}
