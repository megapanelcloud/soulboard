//! SoulBoard: animated sidebar scoreboards for Soulshale, a port of `SimpleScore`.

mod app;
mod commands;
mod config;
mod events;
mod lang;
mod logic;
mod lookup;
mod messages;
mod packets;
mod permissions;
mod placeholders;
mod session;
mod storage;
mod values;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, data_dir};

use crate::app::{App, Setup};
use crate::storage::Store;

struct SoulBoard {
    app: Arc<App>,
}

/// The files of the plugin's folder; the shipped ones when they cannot be used.
fn setup() -> Result<Setup> {
    match Setup::read() {
        Ok((setup, warnings)) => {
            for warning in warnings {
                soulshale_plugin::warn!("{warning}");
            }
            Ok(setup)
        }
        Err(e) => {
            soulshale_plugin::error!("{e}; using the built-in boards until /sb reload works");
            Setup::shipped()
        }
    }
}

impl ConcurrentPlugin for SoulBoard {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let setup = setup()?;
        lang::fill_missing()?;
        let (store, warning) = Store::open(&data_dir()?);
        if let Some(warning) = warning {
            soulshale_plugin::error!("{warning}");
        }
        let app = Arc::new(App::new(setup, store));
        permissions::register(load)?;
        events::players::register(load)?;
        events::client::register(&app)?;
        commands::register(load)?;
        placeholders::register(&app)?;
        Ok(SoulBoard { app })
    }

    fn enable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        session::start_online(&self.app)
    }

    fn disable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        self.app.stopping.store(true, Ordering::SeqCst);
        session::stop_all(&self.app);
        self.app.lookups.stop();
        self.app.save();
        Ok(())
    }
}

soulshale_plugin::export_plugin!(concurrent SoulBoard);
