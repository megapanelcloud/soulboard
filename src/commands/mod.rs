//! `/soulboard`, short `/sb`.

mod help;
mod manage;
mod toggle;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, Invocation};

use crate::SoulBoard;
use crate::messages::{self, Actor, Arg};

type Node = Command<SoulBoard, Concurrent>;

fn actor(inv: &Invocation<'_>) -> Actor {
    inv.player()
        .map_or(Actor::Console, |p| Actor::Player(p.uuid()))
}

/// The player a command is about: the named one, or the sender. A player hidden from the sender
/// is not there for them. Tells the sender when there is none.
fn target(this: &SoulBoard, inv: &Invocation<'_>, named: bool) -> Result<Option<Uuid>> {
    let style = &this.app.setup().settings.style;
    let found = if named {
        let mut found = inv.players("player");
        if let Ok(sender) = inv.player() {
            let own = sender.uuid().to_u128();
            let hidden = sender.hidden()?;
            found.retain(|id| {
                let id = id.to_u128();
                id == own || !hidden.iter().any(|h| h.to_u128() == id)
            });
        }
        found.first().copied()
    } else {
        inv.player().ok().map(|p| p.uuid())
    };
    if found.is_none() {
        let key = if named {
            "soulboard.error.not-online"
        } else {
            "soulboard.error.player"
        };
        messages::fail(style, actor(inv), key, &[]);
    }
    Ok(found)
}

fn name_of(player: Uuid) -> String {
    soulshale_plugin::raw::players::name(player).unwrap_or_else(|_| "?".to_owned())
}

fn word(text: &str) -> Arg<'_> {
    Arg::Word(text)
}

pub fn register(load: &mut Load<SoulBoard, Concurrent>) -> Result<()> {
    for name in ["soulboard", "sb"] {
        let help = |this: &SoulBoard, _: &Ctx<'_>, inv: &Invocation<'_>| {
            help::send(this, actor(inv));
            Ok(1)
        };
        let command = Node::literal(name)
            .requires(crate::permissions::HELP)
            .executes(help)
            .then(Node::literal("help").executes(help))
            .then(toggle::node())
            .then(manage::force())
            .then(manage::info())
            .then(manage::reload_command());
        load.command(command)?;
    }
    Ok(())
}
