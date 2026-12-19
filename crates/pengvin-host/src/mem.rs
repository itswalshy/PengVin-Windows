use std::io;
use std::ops::Range;

pub const PAGE: usize = 4096;
pub const SPACE: Range<usize> = (4 << 20)..(1 << 37);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Access {
    None,
    Read,
    ReadWrite,
    ReadExecute,
    ReadWriteExecute,
}

#[cfg(target_os = "linux")]
#[path = "linux/pages.rs"]
mod pages;
#[cfg(windows)]
#[path = "windows/pages.rs"]
mod pages;
pub use pages::page_size;

#[derive(Debug)]
pub struct Mapping {
    at: usize,
    len: usize,
    readable: bool,
    writable: bool,
}

impl Mapping {
    pub fn anonymous(len: usize, access: Access) -> io::Result<Mapping> {
        let len = len
            .checked_next_multiple_of(page_size())
            .filter(|&len| len > 0 && len <= isize::MAX as usize)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        let at = pages::allocate(len, access)?;
        let (readable, writable) = slices(access);
        Ok(Mapping {
            at,
            len,
            readable,
            writable,
        })
    }

    /// Gives the pages of `range` (offsets into the mapping; the start page-aligned) `access`.
    /// A range reaching past the mapping is refused (`InvalidInput`) before the kernel is asked.
    pub fn protect(&mut self, range: Range<usize>, access: Access) -> io::Result<()> {
        if range.start > range.end || range.end > self.len {
            return Err(io::Error::from(io::ErrorKind::InvalidInput));
        }
        if !range.start.is_multiple_of(page_size()) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if range.is_empty() {
            return Ok(());
        }
        let (readable, writable) = slices(access);
        // SAFETY: the range is within our mapping and the exclusive borrow rules out live slices.
        if let Err(error) = unsafe { pages::protect(self.at + range.start, range.len(), access) } {
            // The kernel may refuse partway, its earlier pages already given `access`.
            self.readable &= readable;
            self.writable &= writable;
            return Err(error);
        }
        if range == (0..self.len) {
            (self.readable, self.writable) = (readable, writable);
        } else {
            self.readable &= readable;
            self.writable &= writable;
        }
        Ok(())
    }

    pub fn addr(&self) -> usize {
        self.at
    }

    pub fn as_slice(&self) -> Option<&[u8]> {
        // SAFETY: `len` bytes from `at` are this mapping's, readable (checked), private, and
        // written through Rust only by `as_mut_slice`, which needs `&mut self`.
        self.readable
            .then(|| unsafe { std::slice::from_raw_parts(self.at as *const u8, self.len) })
    }

    pub fn as_mut_slice(&mut self) -> Option<&mut [u8]> {
        // SAFETY: as `as_slice`, writable too (checked), and `&mut self` makes this borrow the
        // only one.
        self.writable
            .then(|| unsafe { std::slice::from_raw_parts_mut(self.at as *mut u8, self.len) })
    }
}

fn slices(access: Access) -> (bool, bool) {
    (
        matches!(access, Access::Read | Access::ReadWrite),
        access == Access::ReadWrite,
    )
}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: exactly the pages the kernel mapped for this value; `&mut self` means nothing
        // borrows them any more.
        unsafe { pages::release(self.at, self.len) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_to_pages_and_preserves_data_across_protection_changes() {
        let page = page_size();
        let mut region = Mapping::anonymous(page + 1, Access::ReadWrite).unwrap();
        assert_eq!(region.addr() % page, 0);
        assert_eq!(region.as_slice().unwrap(), vec![0; 2 * page]);
        region.as_mut_slice().unwrap()[page] = 91;
        region.protect(page..page + 1, Access::Read).unwrap();
        assert!(region.as_mut_slice().is_none());
        assert_eq!(region.as_slice().unwrap()[page], 91);
        region.protect(0..page, Access::None).unwrap();
        assert!(region.as_slice().is_none());
        region.protect(0..2 * page, Access::ReadWrite).unwrap();
        assert_eq!(region.as_mut_slice().unwrap()[page], 91);
    }

    #[test]
    fn rejects_bad_extents_before_changing_access() {
        for len in [0, usize::MAX, isize::MAX as usize] {
            assert_eq!(
                Mapping::anonymous(len, Access::None).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
        let page = page_size();
        let mut region = Mapping::anonymous(page, Access::ReadWrite).unwrap();
        for range in [1..page, 0..page + 1, page..page - 1] {
            assert_eq!(
                region.protect(range, Access::None).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
        region.protect(0..0, Access::None).unwrap();
        assert!(region.as_mut_slice().is_some());
    }
}
