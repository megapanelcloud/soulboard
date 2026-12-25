//! Sends a sidebar to one client. The server's scoreboard, its teams and other plugins' name
//! tags stay as they are: only one objective of this plugin's own is added.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use soulshale_plugin::abi::network::packet_send;
use soulshale_plugin::nbt::Compound;
use soulshale_plugin::network;
use soulshale_plugin::packets::{self, OutPacket};
use soulshale_plugin::prelude::*;
use soulshale_plugin::scoreboard::{DisplaySlot, Objective};

use crate::app::lock;
use crate::logic::diff::Change;
use crate::logic::sidebar::Sidebar;

pub const OBJECTIVE: &str = "soulboard";
pub const SIDEBAR: i32 = 1;
/// The plugin's own packets pass no listener: its titles go out many times a second, and its own
/// listeners would read every one of them.
const FLAGS: u32 = packet_send::SKIP_LISTENERS;
const KEPT: usize = 4096;

/// The name a row is known by on the client; ties of the score sort by it.
fn holder(slot: usize) -> String {
    format!("sb{slot:02}")
}

fn title(markup: &str, change: bool) -> Result<OutPacket> {
    packets::objective(OBJECTIVE, &Text::mini(markup), false, change)
}

fn packet(change: &Change) -> Result<OutPacket> {
    Ok(match change {
        Change::Create(markup) => title(markup, false)?,
        Change::Title(markup) => title(markup, true)?,
        Change::Display => packets::display_objective(SIDEBAR, OBJECTIVE),
        Change::Line(row) => {
            let text = Text::mini(&row.text);
            let holder = holder(row.slot);
            let mut packet = packets::score(&holder, OBJECTIVE, row.score, Some(&text))?;
            if !row.number {
                let blank = Compound::new().with("type", "blank");
                packet.value_mut().insert("number_format", blank);
            }
            packet
        }
        Change::Remove(slot) => packets::reset_score(&holder(*slot), Some(OBJECTIVE)),
        Change::Destroy => packets::objective_remove(OBJECTIVE),
    })
}

/// Shows again what the board covered: another plugin's objective the client still has, or else
/// the sidebar of the server's scoreboard. Without either the sidebar stays empty.
pub fn restore_sidebar(player: Uuid, sidebar: &Mutex<Sidebar>) -> Result<()> {
    let covered = lock(sidebar).before().map(str::to_owned);
    let name = match covered {
        Some(name) => name,
        None => match Objective::in_slot(DisplaySlot::Sidebar)? {
            Some(objective) => objective.name().to_owned(),
            None => return Ok(()),
        },
    };
    let body = packets::display_objective(SIDEBAR, &name).encode()?;
    lock(sidebar).shows(&name, OBJECTIVE);
    network::send(player, &body, FLAGS)
}

/// Packets already built. Most are the same for everyone (titles, headings, frames of an
/// animation), and building one costs far more than sending it.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<Change, Arc<[u8]>>>);

impl Cache {
    fn body(&self, change: &Change) -> Result<Arc<[u8]>> {
        if let Some(body) = lock(&self.0).get(change) {
            return Ok(Arc::clone(body));
        }
        let body: Arc<[u8]> = packet(change)?.encode()?.into();
        let mut kept = lock(&self.0);
        // Values such as balances make ever new lines, so it starts over when full.
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.insert(change.clone(), Arc::clone(&body));
        Ok(body)
    }

    pub fn send(&self, player: Uuid, changes: &[Change]) -> Result<()> {
        for change in changes {
            network::send(player, &self.body(change)?, FLAGS)?;
        }
        Ok(())
    }
}
