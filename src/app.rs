//! What the parts of the plugin share.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use soulshale_plugin::prelude::*;
use soulshale_plugin::{data_dir, scheduler};

use crate::config::{self, Settings};
use crate::logic::arrivals::Arrivals;
use crate::logic::board::Book;
use crate::logic::crowd::Recent;
use crate::logic::parse;
use crate::lookup::Lookups;
use crate::packets;
use crate::session::Session;
use crate::storage::{self, Store};

/// A world's index and generation.
pub type WorldKey = (u32, u32);

/// The files as last read.
#[derive(Debug, Default)]
pub struct Setup {
    pub settings: Settings,
    pub book: Book,
}

impl Setup {
    /// Reads the three files, writing missing ones; blocks.
    pub fn read() -> std::result::Result<(Setup, Vec<String>), String> {
        let folder = data_dir().map_err(|e| e.to_string())?;
        let file = |name, defaults| storage::read_or_write(&folder, name, defaults);
        let (settings, mut warnings) = Settings::parse(&file("config.toml", config::DEFAULTS)?)?;
        let (book, more) = parse::book(
            &file("boards.toml", config::BOARDS)?,
            &file("conditions.toml", config::CONDITIONS)?,
        )?;
        warnings.extend(more);
        for world in &settings.worlds {
            for name in world.boards.iter().filter(|n| book.find(n).is_none()) {
                warnings.push(format!("config.toml: there is no board {name}"));
            }
        }
        Ok((Setup { settings, book }, warnings))
    }

    /// The shipped files, for when the server's cannot be used.
    pub fn shipped() -> Result<Setup> {
        let (settings, _) = Settings::parse(config::DEFAULTS).map_err(Error::msg)?;
        let (book, _) = parse::book(config::BOARDS, config::CONDITIONS).map_err(Error::msg)?;
        Ok(Setup { settings, book })
    }
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct App {
    setup: RwLock<Arc<Setup>>,
    /// Counts reloads, so kept renderings are dropped.
    generation: AtomicU64,
    pub sessions: Mutex<HashMap<u128, Session>>,
    pub store: Store,
    pub packets: packets::Cache,
    pub arrivals: Mutex<Arrivals>,
    /// Who counts as online, in all worlds and in each.
    pub online: Mutex<Recent<HashSet<u128>>>,
    pub worlds: Mutex<Recent<HashMap<WorldKey, HashSet<u128>>>>,
    pub lookups: Lookups,
    /// Placeholders already reported as unknown.
    warned: Mutex<HashSet<String>>,
    pub stopping: AtomicBool,
}

impl App {
    pub fn new(setup: Setup, store: Store) -> App {
        App {
            setup: RwLock::new(Arc::new(setup)),
            generation: AtomicU64::new(0),
            sessions: Mutex::default(),
            store,
            packets: packets::Cache::default(),
            arrivals: Mutex::default(),
            online: Mutex::default(),
            worlds: Mutex::default(),
            lookups: Lookups::default(),
            warned: Mutex::default(),
            stopping: AtomicBool::new(false),
        }
    }

    pub fn setup(&self) -> Arc<Setup> {
        Arc::clone(&self.setup.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    pub fn replace(&self, setup: Setup) {
        *self.setup.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(setup);
        lock(&self.warned).clear();
        // Before the boards start over, so that they ask the new threads.
        self.lookups.renew();
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    /// Reports each unknown placeholder of the boards once.
    pub fn report_missing(&self, board: &str, names: Vec<String>) {
        for name in names {
            if lock(&self.warned).insert(name.clone()) {
                soulshale_plugin::info!(
                    "board {board}: nothing knows %{name}% (is its plugin installed?); \
                     lines with it are left out"
                );
            }
        }
    }

    /// Writes the players' choices on a background thread.
    pub fn save_soon(self: &Arc<Self>) {
        let app = Arc::clone(self);
        if let Err(e) = scheduler::run_async(move || app.save()) {
            soulshale_plugin::warn!("could not schedule saving: {e}");
        }
    }

    pub fn save(&self) {
        if let Err(e) = self.store.save() {
            soulshale_plugin::error!("could not save data.json: {e}");
        }
    }
}
