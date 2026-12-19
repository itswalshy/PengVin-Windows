//! VK_KHR_win32_surface as defined by vulkan_win32.h.
use super::*;
use std::ptr::null;

pub const VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR: VkStructureType = 1_000_009_000;
pub const WIN32_SURFACE_EXTENSION: &CStr = c"VK_KHR_win32_surface";

#[repr(C)]
pub struct VkWin32SurfaceCreateInfoKHR {
    pub sType: VkStructureType,
    pub pNext: *const c_void,
    pub flags: VkFlags,
    pub hinstance: *mut c_void,
    pub hwnd: *mut c_void,
}

pub type PFN_vkCreateWin32SurfaceKHR = unsafe extern "system" fn(
    VkInstance,
    *const VkWin32SurfaceCreateInfoKHR,
    *const c_void,
    *mut VkSurfaceKHR,
) -> VkResult;

impl VkInstanceFns {
    /// Create a surface with the default Vulkan allocator.
    ///
    /// # Safety
    /// The instance must belong to this dispatch table. The caller must keep the
    /// native window and module alive until vkDestroySurfaceKHR on this instance.
    pub unsafe fn win32_surface(
        &self,
        instance: VkInstance,
        hinstance: *mut c_void,
        hwnd: *mut c_void,
    ) -> Result<VkSurfaceKHR, VkResult> {
        if hinstance.is_null() || hwnd.is_null() {
            return Err(VK_ERROR_SURFACE_LOST_KHR);
        }
        let create = self
            .create_win32_surface_khr
            .ok_or(VK_ERROR_EXTENSION_NOT_PRESENT)?;
        self.destroy_surface_khr
            .ok_or(VK_ERROR_EXTENSION_NOT_PRESENT)?;
        let info = VkWin32SurfaceCreateInfoKHR {
            sType: VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR,
            pNext: null(),
            flags: 0,
            hinstance,
            hwnd,
        };
        let mut surface = VK_NULL_HANDLE;
        // SAFETY: the caller guarantees live handles. Input and output storage span the call.
        let status = unsafe { create(instance, &info, null(), &mut surface) };
        if status != VK_SUCCESS {
            return Err(status);
        }
        if surface == VK_NULL_HANDLE {
            return Err(VK_ERROR_INITIALIZATION_FAILED);
        }
        Ok(surface)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn matches_win64_surface_abi() {
        assert_eq!(size_of::<VkWin32SurfaceCreateInfoKHR>(), 40);
        assert_eq!(offset_of!(VkWin32SurfaceCreateInfoKHR, hinstance), 24);
        assert_eq!(offset_of!(VkWin32SurfaceCreateInfoKHR, hwnd), 32);
    }
}
