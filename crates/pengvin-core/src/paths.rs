use std::fmt;
use std::ops::Deref;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};

const NAME: &str = "PengVIn";

#[cfg(windows)]
#[path = "paths/windows.rs"]
mod platform;
#[cfg(not(windows))]
#[path = "paths/xdg.rs"]
mod platform;
pub use platform::{cache_home, config_home, data_home, home, state_home};

pub fn mods() -> PathBuf {
    data_home().join("mods")
}

pub fn config_file() -> PathBuf {
    config_home().join("config.toml")
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct Place(PathBuf);

impl Place {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let expanded = match path.strip_prefix("~") {
            Ok(rest) => home().join(rest),
            Err(_) => path,
        };
        Self(std::path::absolute(&expanded).unwrap_or(expanded))
    }
}

impl Deref for Place {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Place {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl From<Place> for PathBuf {
    fn from(place: Place) -> Self {
        place.0
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.display().fmt(f)
    }
}

impl<'de> Deserialize<'de> for Place {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        PathBuf::deserialize(deserializer).map(Self::new)
    }
}

pub fn configured(key: &str) -> Option<PathBuf> {
    let text = std::fs::read_to_string(config_file()).ok()?;
    let mut at = &toml::Value::Table(text.parse().ok()?);
    for part in key.split('.') {
        at = at.get(part)?;
    }
    Some(Place::new(at.as_str()?).into())
}
