//! Keep runtime instrumentation outside the platform Vulkan bindings.
pub use pengvin_vulkan::*;
use std::ffi::{CStr, c_char};

pub(crate) fn load_instance(lib: &VulkanLibrary, instance: VkInstance) -> Result<VkInstanceFns, String> {
    let mut inst = VkInstanceFns::load(lib, instance)?;
    inst.get_device_proc_addr = probed_device_proc_addr(inst.get_device_proc_addr);
    Ok(inst)
}

pub(crate) fn load_device(get_proc: PFN_vkGetDeviceProcAddr, device: VkDevice) -> Result<VkDeviceFns, String> {
    let mut dev = VkDeviceFns::load(get_proc, device)?;
    crate::footprint::intercept(&mut dev);
    Ok(dev)
}

static DEVICE_PROC_ADDR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

unsafe extern "system" fn counted_device_proc_addr(device: VkDevice, name: *const c_char) -> Option<PFN_vkVoidFunction> {
    let real = DEVICE_PROC_ADDR.load(std::sync::atomic::Ordering::Acquire);
    // SAFETY: stored by `probed_device_proc_addr` before this function was handed out.
    let real: PFN_vkGetDeviceProcAddr = unsafe { std::mem::transmute(real) };
    // SAFETY: the caller's arguments, as `vkGetDeviceProcAddr` takes them.
    let found = unsafe { real(device, name) }?;
    // SAFETY: a C string the caller passes.
    let text = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    let shown = format!("vk.{}", text.strip_prefix("vk").unwrap_or(&text));
    static UNSTAMPED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // SAFETY: as above, with a name only PengVIn's RADV knows.
    let unstamped = *UNSTAMPED.get_or_init(|| unsafe { real(device, c"vkCmdBeginStampsPENGVIN".as_ptr()) }.is_none());
    let found = if unstamped { crate::vk::probe::stamping(&text, found as usize) } else { found as usize };
    let wrapped = pengvin_probe::wrap(pengvin_probe::Boundary::Vulkan, &shown, found);
    // SAFETY: the driver's function or a thunk that calls it with the same arguments.
    Some(unsafe { std::mem::transmute::<usize, PFN_vkVoidFunction>(wrapped) })
}

pub(crate) fn driver_proc_addr(device: VkDevice, name: &CStr) -> Option<PFN_vkVoidFunction> {
    let real = DEVICE_PROC_ADDR.load(std::sync::atomic::Ordering::Acquire);
    if real == 0 {
        return None;
    }
    // SAFETY: stored by `probed_device_proc_addr` from the driver's `vkGetDeviceProcAddr`.
    let real: PFN_vkGetDeviceProcAddr = unsafe { std::mem::transmute(real) };
    // SAFETY: a C string, as `vkGetDeviceProcAddr` takes it.
    unsafe { real(device, name.as_ptr()) }
}

fn probed_device_proc_addr(real: PFN_vkGetDeviceProcAddr) -> PFN_vkGetDeviceProcAddr {
    if !pengvin_probe::attached() {
        return real;
    }
    DEVICE_PROC_ADDR.store(real as usize, std::sync::atomic::Ordering::Release);
    counted_device_proc_addr
}
