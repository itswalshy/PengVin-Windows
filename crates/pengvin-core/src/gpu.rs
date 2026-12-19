#[cfg(not(windows))]
mod sysfs;
#[cfg(not(windows))]
pub use sysfs::gpus;
#[cfg(windows)]
mod dxgi;
#[cfg(windows)]
pub use dxgi::gpus;

#[derive(Debug, Clone)]
pub struct Gpu {
    #[cfg(not(windows))]
    pub sysfs: std::path::PathBuf,
    #[cfg(windows)]
    pub name: String,
    /// DXGI adapter identity, comparable with Vulkan deviceLUID on this boot.
    #[cfg(windows)]
    pub luid: [u8; 8],
    pub vendor: u32,
    pub device: String,
    pub revision: String,
    pub boot: bool,
    pub memory: u64,
}

fn hex(text: &str) -> Option<u64> {
    u64::from_str_radix(text.trim().trim_start_matches("0x"), 16).ok()
}

impl Gpu {
    pub fn device_id(&self) -> Option<u32> {
        hex(&self.device).and_then(|id| u32::try_from(id).ok())
    }
}
