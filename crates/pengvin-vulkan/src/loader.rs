use super::PFN_vkGetInstanceProcAddr;
use libloading::Library;
use std::sync::OnceLock;

#[non_exhaustive]
pub struct VulkanLibrary {
    pub get_instance_proc_addr: PFN_vkGetInstanceProcAddr,
}

#[cfg(windows)]
fn open() -> Result<Library, libloading::Error> {
    use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};
    // SAFETY: load the system Vulkan loader, excluding the application and current directories.
    unsafe { Library::load_with_flags("vulkan-1.dll", LOAD_LIBRARY_SEARCH_SYSTEM32) }
        .map(Into::into)
}

#[cfg(target_os = "linux")]
fn open() -> Result<Library, libloading::Error> {
    use libloading::os::unix::{Library, RTLD_LOCAL, RTLD_NOW};
    // SAFETY: standard Linux Vulkan loader ABI. Resolve imports immediately as upstream does.
    unsafe { Library::open(Some("libvulkan.so.1"), RTLD_NOW | RTLD_LOCAL) }.map(Into::into)
}

impl VulkanLibrary {
    pub fn load() -> Result<Self, String> {
        // Dispatch tables can outlive the object used to resolve them. Keep one loader
        // reference for the process, including across concurrent adapter queries.
        static SYSTEM: OnceLock<Library> = OnceLock::new();
        if SYSTEM.get().is_none() {
            let lib = open().map_err(|e| format!("cannot load system Vulkan library: {e}"))?;
            let _ = SYSTEM.set(lib);
        }
        let lib = SYSTEM.get().expect("system loader initialized");
        // SAFETY: Vulkan defines this public loader export with the system calling convention.
        let function = unsafe { lib.get::<PFN_vkGetInstanceProcAddr>(b"vkGetInstanceProcAddr\0") }
            .map_err(|e| format!("missing vkGetInstanceProcAddr: {e}"))?;
        Ok(Self {
            get_instance_proc_addr: *function,
        })
    }
}
