//! Check the standard Vulkan path from pengvin-vk/src/vk/host.rs.
use ash::{Entry, Instance, vk};
use std::fmt::Write;

// vk/arena.rs uses SPACE.end, including the low 4 MiB in the GPU span.
const SPAN: u64 = 1 << 37;

pub fn report() -> Result<String, String> {
    // SAFETY: load the system Vulkan loader and keep it alive through instance destruction.
    unsafe {
        #[cfg(windows)]
        let loader = {
            use std::os::windows::ffi::OsStringExt;
            let mut buf = [0u16; 32768];
            let n = windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
                buf.as_mut_ptr(),
                buf.len() as u32,
            ) as usize;
            if n == 0 || n >= buf.len() {
                return Err("Cannot locate Windows system directory".into());
            }
            Entry::load_from(
                std::path::PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]))
                    .join("vulkan-1.dll"),
            )
        };
        #[cfg(not(windows))]
        let loader = Entry::load();
        let entry = loader.map_err(|e| format!("Vulkan loader unavailable: {e}"))?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = entry
            .create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )
            .map_err(|e| format!("Vulkan 1.3 instance: {e}"))?;
        let result = instance
            .enumerate_physical_devices()
            .map_err(|e| e.to_string())
            .and_then(|devices| {
                if devices.is_empty() {
                    return Err("No Vulkan devices reported".into());
                }
                let mut out = String::new();
                for device in devices {
                    out.push_str(&adapter(&instance, device));
                }
                Ok(out)
            });
        instance.destroy_instance(None);
        result
    }
}
fn adapter(i: &Instance, p: vk::PhysicalDevice) -> String {
    // SAFETY: p was enumerated from this live instance. No handles escape.
    unsafe {
        let props = i.get_physical_device_properties(p);
        let f = i.get_physical_device_features(p);
        let mem = i.get_physical_device_memory_properties(p);
        let queues = i.get_physical_device_queue_family_properties(p);
        let name = props
            .device_name_as_c_str()
            .unwrap_or(c"Unknown")
            .to_string_lossy();
        let heaps = &mem.memory_heaps[..mem.memory_heap_count as usize];
        let local = heaps
            .iter()
            .filter(|h| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL))
            .map(|h| h.size >> 20)
            .sum::<u64>();
        let v = props.api_version;
        let mut out = format!(
            "{name}   /   {:04X}:{:04X}\nVulkan {}.{}.{}   •   {local} MiB local heap\n",
            props.vendor_id,
            props.device_id,
            vk::api_version_major(v),
            vk::api_version_minor(v),
            vk::api_version_patch(v)
        );
        if v < vk::API_VERSION_1_3 {
            out.push_str("Probe requires Vulkan 1.3\n");
            return out;
        }
        let mut limits = vk::PhysicalDeviceMaintenance4Properties::default();
        i.get_physical_device_properties2(
            p,
            &mut vk::PhysicalDeviceProperties2::default().push_next(&mut limits),
        );
        let queue = queues
            .iter()
            .position(|q| q.queue_flags.contains(vk::QueueFlags::SPARSE_BINDING));
        let checks = [
            ("sparse binding", f.sparse_binding != 0),
            ("buffer residency", f.sparse_residency_buffer != 0),
            ("aliasing", f.sparse_residency_aliased != 0),
            ("sparse queue", queue.is_some()),
            (
                "address span",
                props.limits.sparse_address_space_size >= SPAN,
            ),
            ("buffer size", limits.max_buffer_size >= SPAN),
        ];
        let missing = checks
            .iter()
            .filter_map(|(s, ok)| (!ok).then_some(*s))
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            out.push_str(&format!("Missing: {}\n\n", missing.join(", ")));
            return out;
        }
        let probe = || -> Result<bool, vk::Result> {
            let qs = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(queue.unwrap() as u32)
                .queue_priorities(&[1.0])];
            let features = vk::PhysicalDeviceFeatures::default()
                .sparse_binding(true)
                .sparse_residency_buffer(true)
                .sparse_residency_aliased(true);
            let device = i.create_device(
                p,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&qs)
                    .enabled_features(&features),
                None,
            )?;
            let flags = vk::BufferCreateFlags::SPARSE_BINDING
                | vk::BufferCreateFlags::SPARSE_RESIDENCY
                | vk::BufferCreateFlags::SPARSE_ALIASED;
            // Reserve only a virtual range. No physical memory is committed.
            let result = device
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(SPAN)
                        .usage(vk::BufferUsageFlags::STORAGE_BUFFER)
                        .flags(flags),
                    None,
                )
                .map(|b| {
                    let req = device.get_buffer_memory_requirements(b);
                    device.destroy_buffer(b, None);
                    mem.memory_types[..mem.memory_type_count as usize]
                        .iter()
                        .enumerate()
                        .any(|(idx, t)| {
                            req.memory_type_bits & (1 << idx) != 0
                                && t.property_flags
                                    .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                        })
                });
            device.destroy_device(None);
            result
        };
        match probe() {
            Ok(true) => out.push_str("Sparse buffer created with local memory support\n"),
            Ok(false) => out.push_str("No compatible local memory type\n"),
            Err(e) => {
                writeln!(out, "Sparse buffer probe failed: {e}").unwrap();
            }
        }
        out.push('\n');
        out
    }
}
