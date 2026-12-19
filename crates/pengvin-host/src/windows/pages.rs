use super::Access;
use std::io;
use std::sync::OnceLock;
use windows_sys::Win32::System::{
    Memory::*,
    SystemInformation::{GetSystemInfo, SYSTEM_INFO},
};

pub fn page_size() -> usize {
    static SIZE: OnceLock<usize> = OnceLock::new();
    *SIZE.get_or_init(|| {
        let mut info = SYSTEM_INFO::default();
        // SAFETY: the system writes a single SYSTEM_INFO to the supplied storage.
        unsafe { GetSystemInfo(&mut info) };
        info.dwPageSize as usize
    })
}

fn protection(access: Access) -> PAGE_PROTECTION_FLAGS {
    match access {
        Access::None => PAGE_NOACCESS,
        Access::Read => PAGE_READONLY,
        Access::ReadWrite => PAGE_READWRITE,
        Access::ReadExecute => PAGE_EXECUTE_READ,
        Access::ReadWriteExecute => PAGE_EXECUTE_READWRITE,
    }
}

pub(super) fn allocate(len: usize, access: Access) -> io::Result<usize> {
    // SAFETY: Windows selects a free address. The returned pages belong to this mapping.
    let ptr = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            len,
            MEM_RESERVE | MEM_COMMIT,
            protection(access),
        )
    };
    if ptr.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(ptr as usize)
}

pub(super) unsafe fn protect(at: usize, len: usize, access: Access) -> io::Result<()> {
    let mut old = 0;
    // SAFETY: the caller owns this checked range within a single committed reservation.
    if unsafe { VirtualProtect(at as *mut _, len, protection(access), &mut old) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) unsafe fn release(at: usize, _len: usize) {
    // SAFETY: MEM_RELEASE takes the original base and a zero size for the whole allocation.
    let result = unsafe { VirtualFree(at as *mut _, 0, MEM_RELEASE) };
    debug_assert_ne!(result, 0, "{}", io::Error::last_os_error());
}
