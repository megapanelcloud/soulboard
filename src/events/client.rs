//! Notices what happens to the client's scoreboard without the plugin: a client that starts
//! over forgets it, and a command or another plugin may clear the sidebar after using it.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulshale_plugin::abi::network::packet_state;
use soulshale_plugin::network;
use soulshale_plugin::prelude::*;

use crate::app::{App, lock};
use crate::packets::{OBJECTIVE, SIDEBAR};
use crate::session::Link;

fn link(app: &App, player: Uuid) -> Option<Arc<Link>> {
    let sessions = lock(&app.sessions);
    sessions.get(&player.to_u128()).map(|s| Arc::clone(&s.link))
}

fn id(name: &str) -> Result<i32> {
    network::packet_id(packet_state::PLAY, true, name)
}

pub fn register(app: &Arc<App>) -> Result<()> {
    // Sent at a join and when a client comes back from the configuration state.
    let shared = Arc::clone(app);
    network::listen(true, packet_state::PLAY, id("minecraft:login")?).handle(move |packet| {
        if let Some(link) = link(&shared, packet.player()) {
            link.lost.store(true, Ordering::SeqCst);
            lock(&link.sidebar).forget();
        }
        Ok(())
    })?;

    // Only a sidebar that stays empty brings the board back: another objective there is
    // somebody's on purpose. The plugin's own packets do not come by here.
    let shared = Arc::clone(app);
    let display = id("minecraft:set_display_objective")?;
    network::listen(true, packet_state::PLAY, display).handle(move |packet| {
        let value = packet.value()?;
        let slot = value.get("slot").and_then(|v| v.as_i64());
        let objective = value.get("objective").and_then(|v| v.as_str());
        if slot == Some(i64::from(SIDEBAR))
            && let Some(link) = link(&shared, packet.player())
        {
            lock(&link.sidebar).shows(objective.unwrap_or_default(), OBJECTIVE);
        }
        Ok(())
    })?;

    // Clearing a sidebar takes its objective from the client; no display packet says so.
    let shared = Arc::clone(app);
    let objective = id("minecraft:set_objective")?;
    network::listen(true, packet_state::PLAY, objective).handle(move |packet| {
        let value = packet.value()?;
        let name = value.get("name").and_then(|v| v.as_str());
        let action = value.get("action").and_then(|a| a.as_compound());
        let method = action.and_then(|a| a.get("method"));
        if let Some(name) = name
            && let Some(link) = link(&shared, packet.player())
        {
            match method.and_then(|m| m.as_str()) {
                Some("remove") => lock(&link.sidebar).removes(name),
                Some("add") => lock(&link.sidebar).adds(name),
                _ => {}
            }
        }
        Ok(())
    })?;
    Ok(())
}
