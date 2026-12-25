//! The only module that touches files: the three TOML files and `data.json`.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::logic::data::Data;

const FILE: &str = "data.json";

/// The text of a file of the plugin's folder, first written from `defaults` when there is none.
pub fn read_or_write(folder: &Path, name: &str, defaults: &str) -> Result<String, String> {
    let path = folder.join(name);
    let read = match fs::read_to_string(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => fs::create_dir_all(folder)
            .and_then(|()| fs::write(&path, defaults))
            .map(|()| defaults.to_owned()),
        read => read,
    };
    read.map_err(|e| format!("{name}: {e}"))
}

pub struct Store {
    path: PathBuf,
    data: Mutex<Data>,
    /// Held while writing, so an older snapshot never replaces a newer one.
    writer: Mutex<()>,
    dirty: AtomicBool,
    /// The file could not be read or set aside, so it is never written over.
    read_only: bool,
}

impl Store {
    /// Loads the file of `folder`. A damaged one is set aside; one that cannot be read or moved
    /// stays as it is and nothing is saved. Either way the store starts empty and says why.
    pub fn open(folder: &Path) -> (Store, Option<String>) {
        let path = folder.join(FILE);
        let (data, warning, read_only) = load(&path);
        let store = Store {
            path,
            data: Mutex::new(data),
            writer: Mutex::new(()),
            dirty: AtomicBool::new(false),
            read_only,
        };
        (store, warning)
    }

    pub fn hidden(&self, player: u128) -> bool {
        let data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        data.hidden.contains(&player)
    }

    /// Returns whether it changed; `save` then writes it.
    pub fn set_hidden(&self, player: u128, hidden: bool) -> bool {
        let mut data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        let changed = data.set_hidden(player, hidden);
        if changed {
            self.dirty.store(true, Ordering::SeqCst);
        }
        changed
    }

    /// Writes the file if something changed; blocks, so not for world threads.
    pub fn save(&self) -> io::Result<()> {
        let _writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        if self.read_only || !self.dirty.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        let written = self.write();
        if written.is_err() {
            self.dirty.store(true, Ordering::SeqCst);
        }
        written
    }

    fn write(&self) -> io::Result<()> {
        // Turned into text outside the lock, which every update takes.
        let data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        let snapshot = data.clone();
        drop(data);
        let text = serde_json::to_string(&snapshot)?;
        let temporary = self.path.with_extension("json.tmp");
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&temporary, text)?;
        fs::rename(&temporary, &self.path)
    }
}

/// The file's data, what to report and whether the file must stay untouched.
fn load(path: &Path) -> (Data, Option<String>, bool) {
    let unsaved = "choices are not saved until the server restarts";
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return (Data::default(), None, false),
        Err(e) => {
            let why = format!("could not read {FILE}: {e}; {unsaved}");
            return (Data::default(), Some(why), true);
        }
    };
    let error = match serde_json::from_slice(&bytes) {
        Ok(data) => return (data, None, false),
        Err(error) => error,
    };
    let aside = path.with_extension("json.broken");
    let kept = !aside.exists() && fs::rename(path, &aside).is_ok();
    let then = if kept {
        "starting empty, the old file is data.json.broken".to_owned()
    } else {
        format!("it cannot be set aside, so {unsaved}")
    };
    let why = format!("{FILE} is damaged: {error}; {then}");
    (Data::default(), Some(why), !kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("soulboard-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_missing_file_is_written_and_an_existing_one_kept() {
        let folder = folder("config").join("new");
        assert_eq!(read_or_write(&folder, "a.toml", "a = 1").unwrap(), "a = 1");
        assert_eq!(read_or_write(&folder, "a.toml", "a = 2").unwrap(), "a = 1");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn choices_survive_a_restart() {
        let folder = folder("restart");
        let (store, warning) = Store::open(&folder);
        assert!(warning.is_none());
        assert!(store.set_hidden(7, true));
        store.save().unwrap();
        assert!(Store::open(&folder).0.hidden(7));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_file_is_set_aside_once_and_never_written_over() {
        let folder = folder("damaged");
        fs::write(folder.join(FILE), "{").unwrap();
        let (store, warning) = Store::open(&folder);
        assert!(warning.is_some_and(|w| w.contains("data.json.broken")));
        store.set_hidden(1, true);
        store.save().unwrap();

        fs::write(folder.join(FILE), "[").unwrap();
        let (store, warning) = Store::open(&folder);
        assert!(warning.is_some_and(|w| w.contains("cannot be set aside")));
        store.set_hidden(1, true);
        store.save().unwrap();
        assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), "[");
        assert_eq!(
            fs::read_to_string(folder.join("data.json.broken")).unwrap(),
            "{"
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
