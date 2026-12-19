//! Win32 CPU set IDs are opaque. Keep them separate from the group-relative
//! logical processor numbers used for core and cache placement.
use super::*;
use std::io;
use windows_sys::Win32::System::SystemInformation::{
    CpuSetInformation, SYSTEM_CPU_SET_INFORMATION,
};
#[cfg(windows)]
use windows_sys::Win32::System::{SystemInformation::GetSystemCpuSetInformation, Threading::*};

struct Snapshot {
    host: (Topology, Placement),
    ids: Vec<(usize, u32)>,
}

fn decode(mut bytes: &[u8], defaults: &[u32], mask: Option<usize>) -> io::Result<Snapshot> {
    let mut entries = Vec::new();
    while !bytes.is_empty() {
        if bytes.len() < 8 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let size = u32::from_ne_bytes(bytes[..4].try_into().unwrap()) as usize;
        if size < 8 || size > bytes.len() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let (record, rest) = bytes.split_at(size);
        bytes = rest;
        if i32::from_ne_bytes(record[4..8].try_into().unwrap()) != CpuSetInformation {
            continue;
        }
        if size < size_of::<SYSTEM_CPU_SET_INFORMATION>() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // SAFETY: the record is long enough and its type identifies the integer-only CpuSet arm.
        let cpu = unsafe {
            record
                .as_ptr()
                .cast::<SYSTEM_CPU_SET_INFORMATION>()
                .read_unaligned()
                .Anonymous
                .CpuSet
        };
        // SAFETY: AllFlags is the byte representation of this flags union.
        let flags = unsafe { cpu.Anonymous1.AllFlags };
        let bit = cpu.LogicalProcessorIndex as usize;
        let index = cpu.Group as usize * 64 + bit;
        if bit >= 64 || index >= MAX_CPUS {
            return Err(io::ErrorKind::Unsupported.into());
        }
        // Allocated to another process, excluded by a default CPU set, or
        // disallowed by the single-group process affinity mask.
        if flags & 0b110 == 0b010
            || (!defaults.is_empty() && !defaults.contains(&cpu.Id))
            || mask.is_some_and(|m| m & (1usize << bit) == 0)
        {
            continue;
        }
        entries.push((index, cpu));
    }
    entries.sort_unstable_by_key(|&(i, _)| i);
    let max = entries
        .iter()
        .map(|(_, c)| c.EfficiencyClass)
        .max()
        .ok_or(io::ErrorKind::NotFound)?;
    let hybrid = entries.iter().any(|(_, c)| c.EfficiencyClass != max);
    let mut topology = Topology::default();
    let mut ids = Vec::new();
    let mut caches = std::collections::BTreeMap::new();
    for &(id, cpu) in &entries {
        let siblings = entries
            .iter()
            .filter(|(_, other)| other.Group == cpu.Group && other.CoreIndex == cpu.CoreIndex)
            .map(|&(i, _)| i)
            .collect();
        let l3 = *caches
            .entry((cpu.Group, cpu.LastLevelCacheIndex))
            .or_insert_with(|| {
                // CPU sets describe sharing, but do not report cache size.
                topology.l3.push(L3 {
                    cpus: CpuSet::new(),
                    size: 0,
                });
                topology.l3.len() - 1
            });
        topology.l3[l3].cpus.insert(id);
        topology.cpus.push(Cpu {
            id,
            siblings,
            core_id: Some(u32::from(cpu.Group) * 64 + u32::from(cpu.CoreIndex)),
            cluster_id: None,
            l3: Some(l3),
            kind: if !hybrid {
                Kind::Only
            } else if cpu.EfficiencyClass == max {
                Kind::Performance
            } else {
                Kind::Efficiency
            },
            base_khz: None,
            highest_perf: None,
        });
        ids.push((id, cpu.Id));
    }
    let placement = place(&topology, &topology.online());
    Ok(Snapshot {
        host: (topology, placement),
        ids,
    })
}

#[cfg(windows)]
fn discover() -> io::Result<Snapshot> {
    // SAFETY: GetCurrentProcess returns a pseudo-handle. Both array queries
    // take the capacity in their documented units and report the actual length.
    unsafe {
        let process = GetCurrentProcess();
        let mut mask = 0;
        let affinity = if GetActiveProcessorGroupCount() == 1 {
            let mut system = 0;
            if GetProcessAffinityMask(process, &mut mask, &mut system) == 0 {
                return Err(io::Error::last_os_error());
            }
            Some(mask)
        } else {
            None
        };
        let mut count = 0;
        let mut defaults = vec![0; MAX_CPUS];
        if GetProcessDefaultCpuSets(
            process,
            defaults.as_mut_ptr(),
            defaults.len() as u32,
            &mut count,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        defaults.truncate(count as usize);
        let mut bytes = 0;
        GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut bytes, process, 0);
        if bytes == 0 {
            return Err(io::Error::last_os_error());
        }
        // Preserve the native 8-byte alignment and retry if CPUs were added between calls.
        for _ in 0..3 {
            let mut storage = vec![0u64; (bytes as usize).div_ceil(8)];
            let capacity = bytes;
            if GetSystemCpuSetInformation(
                storage.as_mut_ptr().cast(),
                capacity,
                &mut bytes,
                process,
                0,
            ) != 0
            {
                let data = std::slice::from_raw_parts(storage.as_ptr().cast(), bytes as usize);
                return decode(data, &defaults, affinity);
            }
            if bytes <= capacity {
                return Err(io::Error::last_os_error());
            }
        }
        Err(io::ErrorKind::Interrupted.into())
    }
}

#[cfg(windows)]
fn snapshot() -> &'static Snapshot {
    static CACHE: std::sync::OnceLock<Snapshot> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        discover().unwrap_or_else(|error| {
            tracing::warn!(%error, "CPU set query failed, leaving thread placement to Windows");
            let topology = Topology::default();
            let placement = place(&topology, &CpuSet::new());
            Snapshot {
                host: (topology, placement),
                ids: Vec::new(),
            }
        })
    })
}

#[cfg(windows)]
pub fn host() -> &'static (Topology, Placement) {
    &snapshot().host
}

#[cfg(windows)]
pub fn allowed() -> CpuSet {
    host().0.online()
}

#[cfg(windows)]
pub fn pin_current(cpus: &CpuSet) -> io::Result<()> {
    let ids: Vec<_> = snapshot()
        .ids
        .iter()
        .filter(|(i, _)| cpus.contains(*i))
        .map(|&(_, id)| id)
        .collect();
    if ids.is_empty() || ids.len() != cpus.len() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    select(&ids)
}

#[cfg(windows)]
pub fn unpin_current() -> io::Result<()> {
    select(&[])
}

#[cfg(windows)]
fn select(ids: &[u32]) -> io::Result<()> {
    let ptr = if ids.is_empty() {
        std::ptr::null()
    } else {
        ids.as_ptr()
    };
    // SAFETY: the ID list is borrowed for the duration of the call. A null
    // pointer and zero count restore the default process selection.
    if unsafe { SetThreadSelectedCpuSets(GetCurrentThread(), ptr, ids.len() as u32) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: u32, group: u16, index: u8, core: u8, class: u8, flags: u8) -> Vec<u8> {
        let mut bytes = vec![0; 32];
        bytes[..4].copy_from_slice(&32_u32.to_ne_bytes());
        bytes[8..12].copy_from_slice(&id.to_ne_bytes());
        bytes[12..14].copy_from_slice(&group.to_ne_bytes());
        bytes[14..20].copy_from_slice(&[index, core, 0, 0, class, flags]);
        bytes
    }

    #[test]
    fn hybrid_smt_and_efficiency_cores() {
        let mut bytes = Vec::new();
        for i in 0..32 {
            let p = i < 16;
            bytes.extend(record(
                100 + u32::from(i),
                0,
                i,
                if p { i / 2 } else { i - 8 },
                u8::from(p),
                0,
            ));
        }
        let result = decode(&bytes, &[], None).unwrap();
        assert_eq!(result.host.0.cores_in(&result.host.0.online()), 24);
        assert_eq!(result.host.1.why, Why::PerformanceCores);
        assert_eq!(result.host.1.workers, (16..32).collect());
        assert_eq!(result.ids[16], (16, 116));
    }

    #[test]
    fn groups_and_process_constraints_are_respected() {
        let data = [
            record(55, 0, 0, 0, 1, 0),
            record(99, 1, 0, 0, 1, 6),
            record(101, 1, 1, 0, 1, 2),
        ]
        .concat();
        let s = decode(&data, &[], None).unwrap();
        assert_eq!(s.ids, [(0, 55), (64, 99)]);
        assert_eq!(s.host.0.l3.len(), 2);
        assert_eq!(s.host.0.cores_in(&s.host.0.online()), 2);
        assert_eq!(decode(&data, &[99], None).unwrap().ids, [(64, 99)]);
        assert!(decode(&data[..32], &[], Some(2)).is_err());
    }

    #[test]
    fn rejects_malformed_records_and_skips_unknown_types() {
        assert!(decode(&[0; 32], &[], None).is_err());
        let mut data = record(1, 0, 0, 0, 0, 0);
        assert!(decode(&data[..31], &[], None).is_err());
        data.splice(0..0, [8, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(decode(&data, &[], None).unwrap().ids, [(0, 1)]);
    }

    #[cfg(windows)]
    #[test]
    fn windows_enumerates_and_selects_an_allowed_processor() {
        std::thread::spawn(|| {
            let processor = allowed().first().expect("at least one available CPU");
            pin_current(&[processor].into_iter().collect()).unwrap();
            let mut selected = 0;
            let mut count = 0;
            // SAFETY: one output entry for the single selected CPU.
            let ok = unsafe {
                GetThreadSelectedCpuSets(GetCurrentThread(), &mut selected, 1, &mut count)
            };
            unpin_current().unwrap();
            assert_ne!(ok, 0);
            assert_eq!(count, 1);
            assert_eq!(selected, snapshot().ids[0].1);
        })
        .join()
        .unwrap();
    }
}
