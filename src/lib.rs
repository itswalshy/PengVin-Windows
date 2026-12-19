pub mod gpu;
use pengvin_core::bench_stats::summarize_intervals;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

pub fn read_text(path: &Path) -> Result<String, String> {
    let mut s = String::new();
    fs::File::open(path)
        .and_then(|f| f.take(16_777_217).read_to_string(&mut s))
        .map_err(|e| e.to_string())?;
    if s.len() > 16_777_216 {
        return Err("File exceeds 16 MiB".into());
    }
    Ok(s)
}
pub fn save(path: &Path, data: &str) -> Result<(), String> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))
        .map_err(|e| e.to_string())?;
    temp.write_all(data.as_bytes())
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    temp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}
pub fn profile(source: &str, output: &str) -> Result<String, String> {
    use toml_edit::{DocumentMut, Item, Table, value};
    if !matches!(output, "monitor" | "1920x1080" | "2560x1440" | "3840x2160") {
        return Err("Unknown output".into());
    }
    let mut doc = source.parse::<DocumentMut>().map_err(|e| e.to_string())?;
    let display = doc
        .entry("display")
        .or_insert(Item::Table(Table::new()))
        .as_table_mut()
        .ok_or("Expected [display] table")?;
    display["output"] = value(output);
    display["frame_start"] = value("present_timed");
    display["frame_latency"] = value(1);
    Ok(doc.to_string())
}
pub fn frames(data: &str) -> Result<String, String> {
    let samples = data
        .lines()
        .enumerate()
        .map(|(i, line)| {
            line.trim()
                .parse::<u64>()
                .ok()
                .filter(|v| *v > 0 && *v <= 60_000_000_000)
                .ok_or_else(|| {
                    format!(
                        "Line {} must be an interval of 1 ns to 60 s in nanoseconds",
                        i + 1
                    )
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let s = summarize_intervals(samples).ok_or("No intervals")?;
    let low = |v: Option<f64>| v.map_or("insufficient samples".into(), |x| format!("{x:.2} fps"));
    Ok(format!(
        "{} intervals   •   {:.2} fps mean\nMedian {:.3} ms   /   Max {:.3} ms\n1% low     {}\n0.1% low   {}",
        s.interval_count,
        s.mean_fps,
        s.median_frame_ms,
        s.max_frame_ms,
        low(s.low_1_percent_fps),
        low(s.low_0_1_percent_fps)
    ))
}
pub fn describe_pe(data: &[u8]) -> Result<String, String> {
    let pe = pengvin_pe::ImageInfo::parse(data).map_err(|e| e.to_string())?;
    Ok(format!(
        "AMD64   /   {}\n{} sections   •   {} imports\nImage size   {} bytes",
        pe.subsystem_name(),
        pe.sections.len(),
        pe.import_count(),
        pe.size_of_image
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intervals() {
        assert!(
            frames(&"10000000\n".repeat(100))
                .unwrap()
                .contains("100.00 fps")
        );
        for bad in ["", "0", "-1", "42\nabc"] {
            assert!(frames(bad).is_err())
        }
    }
    #[test]
    fn roundtrip() {
        let p = profile("# note\n[title]\na = true\n", "2560x1440").unwrap();
        assert!(p.contains("# note") && p.contains("a = true"));
        assert_eq!(profile(&p, "2560x1440").unwrap(), p);
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("profile.toml");
        save(&f, "old").unwrap();
        save(&f, &p).unwrap();
        assert_eq!(read_text(&f).unwrap(), p)
    }
    #[test]
    fn invalid() {
        assert!(profile("display=false", "monitor").is_err());
        assert!(profile("[broken", "monitor").is_err());
        assert!(describe_pe(b"MZ").is_err())
    }
}
