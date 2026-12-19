use std::path::Path;
pub use pengvin_host::cpu::*;

fn text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn number<T: std::str::FromStr>(path: &Path) -> Option<T> {
    text(path)?.trim().parse().ok()
}

fn size(text: &str) -> Option<u64> {
    let text = text.trim();
    let (digits, scale) = match text.as_bytes().last()? {
        b'K' | b'k' => (&text[..text.len() - 1], 1 << 10),
        b'M' | b'm' => (&text[..text.len() - 1], 1 << 20),
        b'G' | b'g' => (&text[..text.len() - 1], 1 << 30),
        _ => (text, 1),
    };
    digits.trim().parse::<u64>().ok().map(|n| n * scale)
}

fn online(cpu_dir: &Path) -> CpuSet {
    if let Some(set) = text(&cpu_dir.join("online")).and_then(|t| CpuSet::parse_list(&t))
        && !set.is_empty()
    {
        return set;
    }
    let Ok(entries) = std::fs::read_dir(cpu_dir) else {
        return CpuSet::new();
    };
    entries
        .filter_map(|e| {
            e.ok()?
                .file_name()
                .to_str()?
                .strip_prefix("cpu")?
                .parse()
                .ok()
        })
        .collect()
}

fn l3_of(cpu_path: &Path) -> Option<L3> {
    let entries = std::fs::read_dir(cpu_path.join("cache")).ok()?;
    let mut indices: Vec<_> = entries
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("index"))
        })
        .map(|e| e.path())
        .collect();
    indices.sort();
    indices.into_iter().find_map(|index| {
        if number::<u32>(&index.join("level"))? != 3 {
            return None;
        }
        if text(&index.join("type")).is_some_and(|t| t.trim() == "Instruction") {
            return None;
        }
        let cpus = CpuSet::parse_list(&text(&index.join("shared_cpu_list"))?)?;
        let size = text(&index.join("size"))
            .and_then(|t| size(&t))
            .unwrap_or(0);
        Some(L3 { cpus, size })
    })
}

fn kinds(root: &Path, cpus: &[Cpu]) -> Option<(CpuSet, CpuSet)> {
    let pmu = |name: &str| {
        text(&root.join("devices").join(name).join("cpus")).and_then(|t| CpuSet::parse_list(&t))
    };
    if let (Some(p), Some(e)) = (pmu("cpu_core"), pmu("cpu_atom"))
        && !p.is_empty()
        && !e.is_empty()
    {
        return Some((p, e));
    }
    let freqs: Vec<u64> = cpus.iter().map(|c| c.base_khz).collect::<Option<_>>()?;
    let lo = *freqs.iter().min()?;
    let hi = *freqs.iter().max()?;
    if lo == 0 || hi * 10 < lo * 12 {
        return None;
    }
    let mid = (lo + hi) / 2;
    let p = cpus
        .iter()
        .filter(|c| c.base_khz > Some(mid))
        .map(|c| c.id)
        .collect();
    let e = cpus
        .iter()
        .filter(|c| c.base_khz <= Some(mid))
        .map(|c| c.id)
        .collect();
    Some((p, e))
}

pub fn read(root: &Path) -> Topology {
    let cpu_dir = root.join("devices/system/cpu");
    let mut topology = Topology::default();
    for id in online(&cpu_dir).iter() {
        let path = cpu_dir.join(format!("cpu{id}"));
        let siblings = text(&path.join("topology/thread_siblings_list"))
            .and_then(|t| CpuSet::parse_list(&t))
            .filter(|s| s.contains(id))
            .unwrap_or_else(|| [id].into_iter().collect());
        let l3 = l3_of(&path).map(
            |l3| match topology.l3.iter().position(|d| d.cpus == l3.cpus) {
                Some(i) => i,
                None => {
                    topology.l3.push(l3);
                    topology.l3.len() - 1
                }
            },
        );
        topology.cpus.push(Cpu {
            id,
            siblings,
            core_id: number(&path.join("topology/core_id")),
            cluster_id: number(&path.join("topology/cluster_id")),
            l3,
            kind: Kind::Only,
            base_khz: number(&path.join("cpufreq/base_frequency")),
            highest_perf: number(&path.join("acpi_cppc/highest_perf")),
        });
    }
    if let Some((p, e)) = kinds(root, &topology.cpus) {
        for cpu in &mut topology.cpus {
            if p.contains(cpu.id) {
                cpu.kind = Kind::Performance;
            } else if e.contains(cpu.id) {
                cpu.kind = Kind::Efficiency;
            }
        }
    }
    topology
}

pub fn allowed() -> CpuSet {
    crate::sys::affinity(0).map_or_else(|_| CpuSet::new(), CpuSet::from)
}

pub fn pin(tid: i32, cpus: &CpuSet) -> std::io::Result<()> {
    crate::sys::set_affinity(tid, cpus.words())
}

pub fn pin_current(cpus: &CpuSet) -> std::io::Result<()> {
    pin(0, cpus)
}

pub fn unpin_current() -> std::io::Result<()> {
    pin_current(&host().1.all())
}

pub fn host() -> &'static (Topology, Placement) {
    static HOST: std::sync::OnceLock<(Topology, Placement)> = std::sync::OnceLock::new();
    HOST.get_or_init(|| {
        let topology = read(Path::new("/sys"));
        let placement = place(&topology, &allowed());
        (topology, placement)
    })
}
