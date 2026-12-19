//! Native threads for the rendering and background worker pools.
use super::{Class, Registration, enter};
use std::io;
use std::thread::{Builder, JoinHandle};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadStackLimits, SetThreadDescription,
};

pub fn register_current(class: Class, name: &str) -> io::Result<Registration> {
    if super::current_registration() != super::NO_REGISTRATION {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let mut description = name
        .encode_utf16()
        .map(|c| if c == 0 { 0xfffd } else { c })
        .collect::<Vec<_>>();
    description.push(0);
    let (mut low, mut high) = (0, 0);
    // SAFETY: both output pointers are valid and the description is a live,
    // null-terminated UTF-16 string for the duration of the call.
    unsafe {
        GetCurrentThreadStackLimits(&mut low, &mut high);
        let status = SetThreadDescription(GetCurrentThread(), description.as_ptr());
        if status < 0 {
            tracing::warn!(status, "SetThreadDescription failed");
        }
    }
    if low == 0 || high <= low {
        return Err(io::Error::other("invalid Windows thread stack limits"));
    }
    Ok(enter(class, name, (low, high)))
}

/// Return only after startup is known to have succeeded. Registration is
/// thread-affine and is removed on normal return or unwind.
pub fn spawn<F, T>(class: Class, name: &str, stack: usize, f: F) -> io::Result<JoinHandle<T>>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    if name.contains('\0') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut builder = Builder::new().name(name.to_owned());
    if stack != 0 {
        builder = builder.stack_size(stack);
    }
    let name = name.to_owned();
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let handle = builder.spawn(move || {
        let _guard = match register_current(class, &name) {
            Ok(guard) => guard,
            Err(error) => {
                let _ = sender.send(Err(error));
                std::panic::resume_unwind(Box::new("thread registration failed"));
            }
        };
        let _ = sender.send(Ok(()));
        f()
    })?;
    let error = match receiver.recv() {
        Ok(Ok(())) => return Ok(handle),
        Ok(Err(error)) => error,
        Err(_) => io::Error::other("thread ended during registration"),
    };
    let _ = handle.join();
    Err(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thread::{current_class, info, tid};

    #[test]
    fn worker_registers_real_stack_bounds_and_leaves_on_return() {
        let id = spawn(Class::Present, "present", 2 << 20, || {
            let id = tid();
            let entry = info(id).unwrap();
            let address = (&raw const entry) as usize;
            assert_eq!(current_class(), Some(Class::Present));
            assert_eq!(entry.name(), "present");
            assert!((entry.stack_low..entry.stack_high).contains(&address));
            assert!(register_current(Class::Io, "duplicate").is_err());
            id
        })
        .unwrap()
        .join()
        .unwrap();
        assert!(info(id).is_none());
    }

    #[test]
    fn unwinding_removes_the_registration() {
        let (send, receive) = std::sync::mpsc::channel();
        let worker = spawn(Class::Compile, "shader", 0, move || {
            send.send(tid()).unwrap();
            panic!("test unwind");
        })
        .unwrap();
        assert!(worker.join().is_err());
        assert!(info(receive.recv().unwrap()).is_none());
    }
}
