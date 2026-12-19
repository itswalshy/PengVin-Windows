use super::Access;
use std::io;

pub fn page_size() -> usize {
    // SAFETY: `sysconf` takes an integer name and reads nothing else.
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) as usize }
}

impl Access {
    pub fn bits(self) -> libc::c_int {
        match self {
            Access::None => libc::PROT_NONE,
            Access::Read => libc::PROT_READ,
            Access::ReadWrite => libc::PROT_READ | libc::PROT_WRITE,
            Access::ReadExecute => libc::PROT_READ | libc::PROT_EXEC,
            Access::ReadWriteExecute => libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC,
        }
    }
}

pub(super) fn allocate(len: usize, access: Access) -> io::Result<usize> {
    let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE;
    // SAFETY: without MAP_FIXED the kernel picks an address where nothing is mapped, so this
    // replaces nothing; the result is a fresh mapping no one else refers to.
    let at = unsafe { libc::mmap(std::ptr::null_mut(), len, access.bits(), flags, -1, 0) };
    if at == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    Ok(at as usize)
}

pub(super) unsafe fn protect(at: usize, len: usize, access: Access) -> io::Result<()> {
    // SAFETY: Mapping checks bounds and owns the range exclusively.
    if unsafe { libc::mprotect(at as *mut _, len, access.bits()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) unsafe fn release(at: usize, len: usize) {
    // SAFETY: the owner is dropping the original region exactly once.
    unsafe { libc::munmap(at as *mut _, len) };
}
