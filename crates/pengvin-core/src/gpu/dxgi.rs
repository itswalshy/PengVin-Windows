//! Enumerate native adapters without requiring a Vulkan loader or vendor tools.
use super::Gpu;
use windows::Win32::Graphics::Dxgi::*;

fn describe(desc: &DXGI_ADAPTER_DESC1, primary: bool) -> Option<Gpu> {
    if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
        return None;
    }
    let end = desc
        .Description
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(desc.Description.len());
    let mut luid = [0; 8];
    luid[..4].copy_from_slice(&desc.AdapterLuid.LowPart.to_le_bytes());
    luid[4..].copy_from_slice(&desc.AdapterLuid.HighPart.to_le_bytes());
    Some(Gpu {
        vendor: desc.VendorId,
        device: format!("0x{:04x}", desc.DeviceId),
        revision: format!("0x{:02x}", desc.Revision),
        name: String::from_utf16_lossy(&desc.Description[..end]),
        luid,
        boot: primary,
        memory: desc.DedicatedVideoMemory as u64,
    })
}

pub fn gpus() -> Vec<Gpu> {
    // SAFETY: request the documented factory interface. windows-rs owns all COM references.
    let factory = match unsafe { CreateDXGIFactory1::<IDXGIFactory1>() } {
        Ok(factory) => factory,
        Err(error) => {
            tracing::warn!(%error, "DXGI factory creation failed");
            return Vec::new();
        }
    };
    let mut adapters = Vec::new();
    for index in 0.. {
        // SAFETY: out-of-range enumeration is documented to return DXGI_ERROR_NOT_FOUND.
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
            Ok(adapter) => adapter,
            Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(error) => {
                tracing::warn!(%error, index, "DXGI enumeration stopped");
                break;
            }
        };
        // SAFETY: this adapter reference remains live through the descriptor query.
        match unsafe { adapter.GetDesc1() } {
            Ok(desc) => adapters.extend(describe(&desc, index == 0)),
            Err(error) => tracing::warn!(%error, index, "DXGI adapter unavailable"),
        }
    }
    adapters
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adapter_identity_and_dedicated_bytes_survive_conversion() {
        let mut desc = DXGI_ADAPTER_DESC1 {
            VendorId: 0x10de,
            DeviceId: 0x2803,
            DedicatedVideoMemory: 8usize << 30,
            SharedSystemMemory: 16usize << 30,
            ..Default::default()
        };
        desc.AdapterLuid.LowPart = 0x12345678;
        desc.AdapterLuid.HighPart = -1;
        desc.Description[..3].copy_from_slice(&[65, 0, 66]);
        let gpu = describe(&desc, true).unwrap();
        assert_eq!(gpu.name, "A");
        assert_eq!(gpu.device_id(), Some(0x2803));
        assert_eq!(gpu.memory, 8u64 << 30);
        assert_eq!(gpu.luid, [0x78, 0x56, 0x34, 0x12, 255, 255, 255, 255]);
        desc.Flags = DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32;
        assert!(describe(&desc, false).is_none());
    }
}
