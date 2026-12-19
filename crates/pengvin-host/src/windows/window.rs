//! Hidden top-level window for querying presentation support before a title opens.
//! HWND is a raw pointer, so the owner cannot move to another thread.
use std::io;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP},
};

pub struct ProbeWindow {
    module: HINSTANCE,
    window: HWND,
}

impl ProbeWindow {
    pub fn new() -> io::Result<Self> {
        // SAFETY: null requests the executable's module. It remains loaded for the process lifetime.
        let module = unsafe { GetModuleHandleW(null()) };
        if module.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: STATIC is a built-in Win32 class. No parent, menu or custom creation data.
        // WS_VISIBLE is deliberately absent. Vulkan requires a real window, not HWND_MESSAGE.
        let window = unsafe {
            CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                windows_sys::core::w!("PengVIn"),
                WS_POPUP,
                0,
                0,
                64,
                64,
                null_mut(),
                null_mut(),
                module,
                null(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { module, window })
    }

    /// Borrowed handles. Destroy any associated surface before dropping the window.
    pub fn handles(&self) -> (HINSTANCE, HWND) {
        (self.module, self.window)
    }
}

impl Drop for ProbeWindow {
    fn drop(&mut self) {
        // SAFETY: this owner is thread-affine and created the window on the calling thread.
        let ok = unsafe { DestroyWindow(self.window) };
        debug_assert_ne!(ok, 0, "{}", io::Error::last_os_error());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, IsWindowVisible};

    #[test]
    fn probe_is_hidden_and_released_on_drop() {
        let window = ProbeWindow::new().unwrap();
        let (module, hwnd) = window.handles();
        assert!(!module.is_null());
        // SAFETY: the handle belongs to this thread and the window is still alive.
        unsafe {
            assert_ne!(IsWindow(hwnd), 0);
            assert_eq!(IsWindowVisible(hwnd), 0);
        }
        drop(window);
        // SAFETY: IsWindow accepts invalidated handles and returns zero for them.
        assert_eq!(unsafe { IsWindow(hwnd) }, 0);
    }
}
