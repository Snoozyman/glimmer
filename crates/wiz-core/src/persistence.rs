//! JSON persistence for the list of known lights.

use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const STATE_VERSION: u32 = 1;

/// The subset of a light that is persisted between runs.
///
/// `mac` is kept so a custom `name` can be matched again after DHCP assigns
/// the bulb a different IP address, and so a bulb whose address another bulb took is
/// remembered without one until it is seen again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedLight {
    /// IPv4 address at the time the list was saved. `None` for a bulb whose
    /// address was taken by another bulb before it was seen again.
    #[serde(default)]
    pub ip: Option<Ipv4Addr>,
    /// MAC address, if discovery has seen the bulb.
    #[serde(default)]
    pub mac: Option<String>,
    /// Custom name, if one has been set.
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedState {
    #[serde(default = "default_version")]
    version: u32,
    #[serde(default)]
    lights: Vec<SavedLight>,
}

fn default_version() -> u32 {
    STATE_VERSION
}

/// Errors from reading or writing the state file.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The file could not be read or written.
    #[error("failed to read state file: {0}")]
    Read(#[from] std::io::Error),

    /// The file does not contain valid state JSON.
    #[error("failed to parse state file: {0}")]
    Parse(#[from] serde_json::Error),
}

/// A JSON-backed store for the list of known lights.
///
/// Writes are atomic: data goes to a temporary file which is then renamed over
/// the target. A missing or empty file loads as an empty list, while corrupt
/// JSON returns [`StoreError::Parse`].
///
/// # Format
///
/// ```json
/// {
///   "version": 1,
///   "lights": [
///     { "ip": "192.0.2.42", "mac": "aabbccddeeff", "name": "Desk" }
///   ]
/// }
/// ```
#[derive(Debug, Clone)]
pub struct StateStore {
    path: PathBuf,
}

impl StateStore {
    /// Creates a store for `path`.
    ///
    /// The filesystem is not touched until [`load`](Self::load) or
    /// [`save`](Self::save) is called.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns the state file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads the saved lights.
    ///
    /// Returns an empty list when the file does not exist or is empty.
    ///
    /// # Errors
    /// Returns [`StoreError::Read`] if the file cannot be read and
    /// [`StoreError::Parse`] if it is not valid state JSON.
    pub fn load(&self) -> Result<Vec<SavedLight>, StoreError> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }

        let contents = fs::read_to_string(&self.path)?;
        if contents.trim().is_empty() {
            return Ok(Vec::new());
        }

        let state: PersistedState = serde_json::from_str(&contents)?;
        Ok(state.lights)
    }

    /// Renames the state file to `<name>.corrupt-<unix seconds>` next to it,
    /// and returns the new path.
    ///
    /// Used when the file cannot be parsed, so the next save starts a fresh
    /// file instead of overwriting one that might still be recovered by hand.
    ///
    /// # Errors
    /// Returns the I/O error if the file cannot be renamed.
    pub fn quarantine(&self) -> std::io::Result<PathBuf> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or_default();
        let mut name = self
            .path
            .file_name()
            .map(|name| name.to_os_string())
            .unwrap_or_else(|| "lights.json".into());
        name.push(format!(".corrupt-{stamp}"));
        let target = self.path.with_file_name(name);

        fs::rename(&self.path, &target)?;
        Ok(target)
    }

    /// Saves `lights`, creating the parent directory if needed.
    ///
    /// # Errors
    /// Returns [`StoreError::Read`] if the directory or temporary file cannot
    /// be written, or [`StoreError::Parse`] if the state cannot be serialized.
    pub fn save(&self, lights: &[SavedLight]) -> Result<(), StoreError> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }

        let state = PersistedState {
            version: STATE_VERSION,
            lights: lights.to_vec(),
        };
        let data = serde_json::to_vec_pretty(&state)?;
        let temp_path = self.path.with_extension("json.tmp");

        // The list holds the bulbs' addresses, so only the owner may read it.
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&temp_path)?;
        std::io::Write::write_all(&mut file, &data)?;
        drop(file);

        // Replaces the old file in one step on every platform (on Windows,
        // MoveFileExW with MOVEFILE_REPLACE_EXISTING).
        fs::rename(&temp_path, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn state_file_is_private_to_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lights.json");
        StateStore::new(path.clone()).save(&[]).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn round_trips_saved_lights() {
        let dir = tempfile::tempdir().unwrap();
        let store = StateStore::new(dir.path().join("lights.json"));
        let lights = vec![
            SavedLight {
                ip: Some("192.0.2.42".parse().unwrap()),
                mac: Some("aa:bb:cc:dd:ee:ff".into()),
                name: Some("Desk".into()),
            },
            SavedLight {
                ip: None,
                mac: Some("112233445566".into()),
                name: Some("Lamp".into()),
            },
        ];

        store.save(&lights).unwrap();
        assert_eq!(store.load().unwrap(), lights);
    }

    #[test]
    fn missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let store = StateStore::new(dir.path().join("lights.json"));
        assert!(store.load().unwrap().is_empty());
    }

    #[test]
    fn empty_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lights.json");
        fs::write(&path, "").unwrap();
        let store = StateStore::new(path);
        assert!(store.load().unwrap().is_empty());
    }

    #[test]
    fn corrupt_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lights.json");
        fs::write(&path, "{ not json").unwrap();
        let store = StateStore::new(path);
        assert!(store.load().is_err());
    }

    #[test]
    fn quarantine_moves_the_file_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lights.json");
        fs::write(&path, "{ not json").unwrap();
        let store = StateStore::new(&path);

        let moved_to = store.quarantine().unwrap();

        assert!(!path.exists());
        assert_eq!(fs::read_to_string(&moved_to).unwrap(), "{ not json");
        let moved_name = moved_to.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            moved_name.starts_with("lights.json.corrupt-"),
            "{moved_name}"
        );
    }
}
