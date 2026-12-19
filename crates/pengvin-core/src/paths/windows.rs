//! Keep settings in roaming data and machine-specific state on this PC.
use super::{NAME, PathBuf};
use std::{ffi::OsString, os::windows::ffi::OsStringExt};
use windows::{
    Win32::{System::Com::CoTaskMemFree, UI::Shell::*},
    core::GUID,
};

fn known(id: &GUID, variable: &str) -> Option<PathBuf> {
    // SAFETY: known folder IDs are constants. None selects the current user's token.
    let path = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None) }
        .ok()
        .map(|raw| {
            // SAFETY: the shell returned a terminated string owned by this call.
            let value = unsafe { OsString::from_wide(raw.as_wide()) };
            // SAFETY: the string has been copied and must be released by the COM allocator.
            unsafe { CoTaskMemFree(Some(raw.0.cast())) };
            PathBuf::from(value)
        });
    path.or_else(|| std::env::var_os(variable).map(PathBuf::from))
        .filter(|p| p.is_absolute())
}

pub fn home() -> PathBuf {
    known(&FOLDERID_Profile, "USERPROFILE").unwrap_or_else(std::env::temp_dir)
}

pub fn config_home() -> PathBuf {
    known(&FOLDERID_RoamingAppData, "APPDATA")
        .unwrap_or_else(|| home().join("AppData/Roaming"))
        .join(NAME)
}

pub fn data_home() -> PathBuf {
    known(&FOLDERID_LocalAppData, "LOCALAPPDATA")
        .unwrap_or_else(|| home().join("AppData/Local"))
        .join(NAME)
}

pub fn cache_home() -> PathBuf {
    data_home().join("Cache")
}
pub fn state_home() -> PathBuf {
    data_home().join("State")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_paths_are_absolute_and_cache_is_separate() {
        for folder in [
            home(),
            config_home(),
            data_home(),
            cache_home(),
            state_home(),
        ] {
            assert!(folder.is_absolute(), "{folder:?}");
        }
        assert_ne!(cache_home(), state_home());
        assert!(cache_home().starts_with(data_home()));
        assert!(super::super::config_file().ends_with("PengVIn/config.toml"));
    }
}
