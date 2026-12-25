//! Joining, leaving and changes that ask for another board.

use std::sync::atomic::Ordering;
use std::time::Instant;

use soulshale_plugin::Concurrent;
use soulshale_plugin::prelude::*;

use crate::SoulBoard;
use crate::app::lock;
use crate::session;

pub fn register(load: &mut Load<SoulBoard, Concurrent>) -> Result<()> {
    load.on::<event::PlayerJoin>().handle(|this, _ctx, e| {
        let id = e.player().to_u128();
        lock(&this.app.arrivals).joined(id, Instant::now());
        session::start(&this.app, e.player());
        Ok(())
    })?;
    load.on::<event::PlayerLeave>().handle(|this, _ctx, e| {
        lock(&this.app.arrivals).left(e.player().to_u128());
        session::stop(&this.app, e.player());
        Ok(())
    })?;
    // The entity is a new one after a death, so its task starts anew.
    load.on::<event::PlayerRespawn>().handle(|this, _ctx, e| {
        session::start(&this.app, e.player());
        Ok(())
    })?;
    load.on::<event::PlayerChangeWorld>()
        .handle(|this, _ctx, e| {
            let id = e.player().to_u128();
            if let Some(session) = lock(&this.app.sessions).get(&id) {
                session.link.changed.store(true, Ordering::SeqCst);
            }
            Ok(())
        })?;
    Ok(())
}
