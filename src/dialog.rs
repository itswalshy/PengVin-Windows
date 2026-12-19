use super::*;
use std::{
    cell::RefCell, ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf, ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::Dialogs::*, WindowsAndMessaging::*},
};
const OUTPUTS: [&str; 4] = ["monitor", "1920x1080", "2560x1440", "3840x2160"];
thread_local! {
 static SCAN:RefCell<Option<std::thread::JoinHandle<String>>>=RefCell::default();
 static CONFIG:RefCell<String>=RefCell::default();
 static REPORT:RefCell<String>=RefCell::default();
}
fn wide(t: &str) -> Vec<u16> {
    t.encode_utf16().chain([0]).collect()
}
fn choose(h: HWND, write: bool, ext: &str) -> Result<Option<PathBuf>, String> {
    let mut buf = vec![0u16; 32768];
    let filter = wide(&format!("*.{ext}\0*.{ext}\0All files\0*.*\0"));
    let suffix = wide(ext);
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        hwndOwner: h,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as _,
        lpstrDefExt: suffix.as_ptr(),
        Flags: OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if write {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    // SAFETY: pointers are backed by live buffers throughout this synchronous call.
    unsafe {
        let ok = if write {
            GetSaveFileNameW(&mut o)
        } else {
            GetOpenFileNameW(&mut o)
        };
        if ok == 0 {
            let err = CommDlgExtendedError();
            return if err == 0 {
                Ok(None)
            } else {
                Err(format!("File dialog error {err}"))
            };
        }
    }
    let end = buf.iter().position(|v| *v == 0).ok_or("Invalid path")?;
    Ok(Some(OsString::from_wide(&buf[..end]).into()))
}
fn display(h: HWND, label: &str, data: String) {
    // SAFETY: h is the current dialog. SetDlgItemTextW copies each string.
    unsafe {
        SetDlgItemTextW(h, 102, wide(label).as_ptr());
        SetDlgItemTextW(h, 110, wide(&data.replace('\n', "\r\n")).as_ptr());
    }
    REPORT.replace(data);
}
fn act(h: HWND, id: u16) -> Result<(), String> {
    let ext = match id {
        11 | 13 => "txt",
        12 => "exe",
        14 | 15 => "toml",
        _ => return Ok(()),
    };
    let Some(path) = choose(h, id == 13 || id == 15, ext)? else {
        return Ok(());
    };
    match id {
        11 => display(h, "Frame timing", frames(&read_text(&path)?)?),
        12 => {
            let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
            use std::io::Read;
            let mut b = Vec::new();
            f.take(256 * 1024 * 1024 + 1)
                .read_to_end(&mut b)
                .map_err(|e| e.to_string())?;
            if b.len() > 256 * 1024 * 1024 {
                return Err("PE exceeds 256 MiB".into());
            }
            display(h, "Executable metadata", describe_pe(&b)?)
        }
        13 => REPORT.with_borrow(|s| save(&path, s))?,
        14 => {
            let s = read_text(&path)?;
            profile(&s, "monitor")?;
            CONFIG.replace(s);
            display(
                h,
                "Profile imported",
                format!(
                    "{}\nSelect the output size before exporting a copy.",
                    path.display()
                ),
            );
        }
        15 => {
            // SAFETY: combo belongs to the live dialog.
            let idx = unsafe { SendDlgItemMessageW(h, 120, CB_GETCURSEL, 0, 0) } as usize;
            let output = OUTPUTS.get(idx).ok_or("Select an output")?;
            CONFIG.with_borrow(|s| save(&path, &profile(s, output)?))?;
            display(
                h,
                "Profile exported",
                format!("{}\nOutput: {output}", path.display()),
            );
        }
        _ => {}
    }
    Ok(())
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    // SAFETY: Windows supplies valid dialog and drawing handles for each message.
    unsafe {
        match msg {
            WM_INITDIALOG => {
                let dark = 1i32;
                DwmSetWindowAttribute(
                    h,
                    DWMWA_USE_IMMERSIVE_DARK_MODE as _,
                    (&dark as *const i32).cast(),
                    4,
                );
                for size in OUTPUTS {
                    SendDlgItemMessageW(h, 120, CB_ADDSTRING, 0, wide(size).as_ptr() as isize);
                }
                SendDlgItemMessageW(h, 120, CB_SETCURSEL, 0, 0);
                PostMessageW(h, WM_COMMAND, 10, 0);
            }
            WM_COMMAND => match w as u16 {
                2 => {
                    EndDialog(h, 0);
                }
                10 => {
                    if SCAN.with_borrow(Option::is_none) {
                        match std::thread::Builder::new()
                            .name("Vulkan scan".into())
                            .spawn(hardware)
                        {
                            Ok(job) => {
                                SCAN.replace(Some(job));
                                display(
                                    h,
                                    "Hardware and diagnostics",
                                    "Checking adapters...".into(),
                                );
                                if SetTimer(h, 1, 100, None) == 0 {
                                    SCAN.take();
                                    display(
                                        h,
                                        "Scan stopped",
                                        std::io::Error::last_os_error().to_string(),
                                    );
                                }
                            }
                            Err(e) => display(h, "Scan unavailable", e.to_string()),
                        }
                    }
                }
                id => {
                    if let Err(e) = act(h, id) {
                        MessageBoxW(
                            h,
                            wide(&e).as_ptr(),
                            wide("PengVIn Inspector").as_ptr(),
                            MB_ICONERROR,
                        );
                    }
                }
            },
            WM_TIMER if w == 1 => {
                if SCAN.with_borrow(|s| s.as_ref().is_some_and(|j| j.is_finished())) {
                    KillTimer(h, 1);
                    if let Some(job) = SCAN.take() {
                        let data = job
                            .join()
                            .unwrap_or_else(|_| "Hardware probe failed".into());
                        if REPORT.with_borrow(|s| s == "Checking adapters...") {
                            display(h, "Hardware and diagnostics", data);
                        }
                    }
                }
            }
            WM_CLOSE => {
                EndDialog(h, 0);
            }
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
                let dc = w as HDC;
                let panel = GetDlgItem(h, 110) == l as HWND;
                let bg = if panel { 0x342a22 } else { 0x211a15 };
                SetBkColor(dc, bg);
                SetTextColor(dc, if panel { 0xf9f5ef } else { 0xeedb9f });
                SetDCBrushColor(dc, bg);
                return GetStockObject(DC_BRUSH) as isize;
            }
            _ => return 0,
        }
        1
    }
}
pub fn run() {
    // SAFETY: resource 100 is linked from inspector.rc. The dialog owns its message loop.
    unsafe {
        if DialogBoxParamW(
            GetModuleHandleW(std::ptr::null()),
            100 as _,
            null_mut(),
            Some(procedure),
            0,
        ) == -1
        {
            let e = std::io::Error::last_os_error();
            MessageBoxW(
                null_mut(),
                wide(&e.to_string()).as_ptr(),
                wide("Cannot open Inspector").as_ptr(),
                MB_ICONERROR,
            );
            std::process::exit(1)
        }
    }
}

// Mirrors the range considered by pengvin-linux::mem::Table::hold.
// Report gaps in the current process without changing any mapping.
pub fn address_report() -> String {
    use windows_sys::Win32::System::Memory::*;
    let mut pos = 4usize << 20;
    let end = 1usize << 37;
    let mut occupied = 0;
    let mut count = 0;
    while pos < end {
        let mut info = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: VirtualQuery only inspects the current process and writes a full descriptor.
        if unsafe { VirtualQuery(pos as _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0
        {
            return format!("Address scan failed: {}", std::io::Error::last_os_error());
        }
        let next = (info.BaseAddress as usize)
            .saturating_add(info.RegionSize)
            .min(end);
        if next <= pos {
            return "Inconsistent address map".into();
        }
        if info.State != MEM_FREE {
            occupied += next - pos;
            count += 1;
        }
        pos = next;
    }
    format!(
        "Inspector mappings in 4 MiB to 128 GiB: {count} regions, {} KiB occupied",
        occupied >> 10
    )
}
