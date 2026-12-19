//! Topology and placement policy shared across native host backends.
use std::fmt;

pub const MAX_CPUS: usize = 1024;
pub const MIN_TITLE_CPUS: usize = 8;
pub const MIN_WORKER_CPUS: usize = 2;
pub const IO_MAX: usize = 8;
pub const IO_MIN: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CpuSet {
    bits: [u64; MAX_CPUS / 64],
}

impl From<[u64; MAX_CPUS / 64]> for CpuSet {
    fn from(bits: [u64; MAX_CPUS / 64]) -> CpuSet {
        CpuSet { bits }
    }
}

impl Default for CpuSet {
    fn default() -> CpuSet {
        CpuSet::new()
    }
}

impl CpuSet {
    pub const fn new() -> CpuSet {
        CpuSet {
            bits: [0; MAX_CPUS / 64],
        }
    }

    pub fn words(&self) -> &[u64; MAX_CPUS / 64] {
        &self.bits
    }

    pub fn insert(&mut self, cpu: usize) {
        if cpu < MAX_CPUS {
            self.bits[cpu / 64] |= 1 << (cpu % 64);
        }
    }

    pub fn contains(&self, cpu: usize) -> bool {
        cpu < MAX_CPUS && self.bits[cpu / 64] >> (cpu % 64) & 1 != 0
    }

    pub fn len(&self) -> usize {
        self.bits.iter().map(|w| w.count_ones() as usize).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.bits.iter().all(|&w| w == 0)
    }

    pub fn first(&self) -> Option<usize> {
        self.iter().next()
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        (0..MAX_CPUS).filter(|&c| self.contains(c))
    }

    pub fn and(&self, other: &CpuSet) -> CpuSet {
        let mut out = *self;
        for (a, b) in out.bits.iter_mut().zip(other.bits) {
            *a &= b;
        }
        out
    }

    pub fn or(&self, other: &CpuSet) -> CpuSet {
        let mut out = *self;
        for (a, b) in out.bits.iter_mut().zip(other.bits) {
            *a |= b;
        }
        out
    }

    pub fn without(&self, other: &CpuSet) -> CpuSet {
        let mut out = *self;
        for (a, b) in out.bits.iter_mut().zip(other.bits) {
            *a &= !b;
        }
        out
    }

    pub fn parse_list(text: &str) -> Option<CpuSet> {
        let mut set = CpuSet::new();
        let text = text.trim();
        if text.is_empty() {
            return Some(set);
        }
        for part in text.split(',') {
            let (lo, hi) = match part.split_once('-') {
                Some((lo, hi)) => (
                    lo.trim().parse::<usize>().ok()?,
                    hi.trim().parse::<usize>().ok()?,
                ),
                None => {
                    let n = part.trim().parse::<usize>().ok()?;
                    (n, n)
                }
            };
            if lo > hi || hi >= MAX_CPUS {
                return None;
            }
            (lo..=hi).for_each(|c| set.insert(c));
        }
        Some(set)
    }
}

impl FromIterator<usize> for CpuSet {
    fn from_iter<I: IntoIterator<Item = usize>>(iter: I) -> CpuSet {
        let mut set = CpuSet::new();
        iter.into_iter().for_each(|c| set.insert(c));
        set
    }
}

impl fmt::Display for CpuSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        let mut cpus = self.iter().peekable();
        while let Some(lo) = cpus.next() {
            let mut hi = lo;
            while cpus.peek() == Some(&(hi + 1)) {
                hi = cpus.next().unwrap_or(hi);
            }
            if !first {
                f.write_str(",")?;
            }
            first = false;
            if lo == hi {
                write!(f, "{lo}")?;
            } else {
                write!(f, "{lo}-{hi}")?;
            }
        }
        Ok(())
    }
}

impl fmt::Debug for CpuSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CpuSet({self})")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Only,
    Performance,
    Efficiency,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cpu {
    pub id: usize,
    pub siblings: CpuSet,
    pub core_id: Option<u32>,
    pub cluster_id: Option<i64>,
    pub l3: Option<usize>,
    pub kind: Kind,
    pub base_khz: Option<u64>,
    /// `acpi_cppc/highest_perf`. Kept for the log only: AMD's preferred-core ranking gives it a
    /// different value per core on parts whose cores are all alike, so it does not decide a kind.
    pub highest_perf: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct L3 {
    pub cpus: CpuSet,
    pub size: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Topology {
    pub cpus: Vec<Cpu>,
    pub l3: Vec<L3>,
}

impl Topology {
    pub fn online(&self) -> CpuSet {
        self.cpus.iter().map(|c| c.id).collect()
    }

    pub fn cores_in(&self, set: &CpuSet) -> usize {
        let mut seen: Vec<CpuSet> = Vec::new();
        for cpu in self.cpus.iter().filter(|c| set.contains(c.id)) {
            if !seen.contains(&cpu.siblings) {
                seen.push(cpu.siblings);
            }
        }
        seen.len()
    }

    fn of_kind(&self, kind: Kind) -> CpuSet {
        self.cpus
            .iter()
            .filter(|c| c.kind == kind)
            .map(|c| c.id)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Domains { sim: usize, render: usize },
    Domain(usize),
    PerformanceCores,
    OneDomain,
    TooSmall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub sim: CpuSet,
    pub render: CpuSet,
    pub workers: CpuSet,
    pub io_workers: usize,
    pub why: Why,
}

impl Placement {
    pub fn partitioned(&self) -> bool {
        self.sim != self.workers
    }

    pub fn all(&self) -> CpuSet {
        self.sim.or(&self.render).or(&self.workers)
    }
}

fn io_count(topology: &Topology, set: &CpuSet) -> usize {
    topology
        .cores_in(set)
        .clamp(1, IO_MAX)
        .max(IO_MIN.min(set.len()))
}

pub fn place(topology: &Topology, allowed: &CpuSet) -> Placement {
    let online = topology.online();
    let usable = match online.and(allowed) {
        none if none.is_empty() => online,
        some => some,
    };
    let whole = |why| Placement {
        sim: usable,
        render: usable,
        workers: usable,
        io_workers: io_count(topology, &usable),
        why,
    };
    let mut domains: Vec<(usize, CpuSet)> = Vec::new();
    for (i, d) in topology.l3.iter().enumerate() {
        let cpus = d.cpus.and(&usable);
        if !cpus.is_empty() && !domains.iter().any(|(_, c)| *c == cpus) {
            domains.push((i, cpus));
        }
    }
    if domains.len() >= 2 {
        let Some((sim_at, sim)) = largest(topology, &domains, None) else {
            return whole(Why::TooSmall);
        };
        let rest = usable.without(&sim);
        if rest.len() < MIN_WORKER_CPUS {
            return whole(Why::TooSmall);
        }
        let Some((render_at, render)) = largest(topology, &domains, Some(sim_at)) else {
            return Placement {
                sim,
                render: sim,
                workers: rest,
                io_workers: io_count(topology, &rest),
                why: Why::Domain(sim_at),
            };
        };
        let workers = match rest.without(&render) {
            apart if apart.len() >= MIN_WORKER_CPUS => apart,
            _ => rest,
        };
        return Placement {
            sim,
            render,
            workers,
            io_workers: io_count(topology, &workers),
            why: Why::Domains {
                sim: sim_at,
                render: render_at,
            },
        };
    }
    let performance = topology.of_kind(Kind::Performance).and(&usable);
    let efficiency = topology.of_kind(Kind::Efficiency).and(&usable);
    if !performance.is_empty() && !efficiency.is_empty() {
        if efficiency.len() < MIN_WORKER_CPUS {
            return whole(Why::TooSmall);
        }
        return Placement {
            sim: usable,
            render: usable,
            workers: efficiency,
            io_workers: io_count(topology, &efficiency),
            why: Why::PerformanceCores,
        };
    }
    whole(Why::OneDomain)
}

fn largest(
    topology: &Topology,
    domains: &[(usize, CpuSet)],
    besides: Option<usize>,
) -> Option<(usize, CpuSet)> {
    domains
        .iter()
        .filter(|(i, cpus)| Some(*i) != besides && cpus.len() >= MIN_TITLE_CPUS)
        .max_by_key(|(i, cpus)| {
            (
                topology.l3[*i].size,
                cpus.len(),
                std::cmp::Reverse(cpus.first()),
            )
        })
        .copied()
}

#[cfg(any(windows, test))]
#[path = "windows/cpu.rs"]
mod windows;
#[cfg(windows)]
pub use windows::{allowed, host, pin_current, unpin_current};
