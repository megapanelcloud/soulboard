//! `/sb toggle [on|off]` and `/sb toggle <player> [on|off]`; the choice is kept.

use std::sync::atomic::Ordering;

use soulshale_plugin::Invocation;
use soulshale_plugin::prelude::*;

use super::{Node, actor, name_of, target, word};
use crate::SoulBoard;
use crate::app::lock;
use crate::messages::{self, Actor};
use crate::permissions;

/// `on` of `None` switches to the other state.
fn run(this: &SoulBoard, inv: &Invocation<'_>, named: bool, on: Option<bool>) -> Result<i32> {
    let Some(player) = target(this, inv, named)? else {
        return Ok(0);
    };
    let app = &this.app;
    let id = player.to_u128();
    let on = on.unwrap_or_else(|| app.store.hidden(id));
    if app.store.set_hidden(id, !on) {
        app.save_soon();
    }
    if let Some(session) = lock(&app.sessions).get(&id) {
        session.link.changed.store(true, Ordering::SeqCst);
    }
    let style = &app.setup().settings.style;
    let own = matches!(actor(inv), Actor::Player(sender) if sender.to_u128() == id);
    let name = name_of(player);
    match (own, on) {
        (true, true) => messages::tell(style, actor(inv), "soulboard.shown", &[]),
        (true, false) => {
            let back = [word("/sb toggle")];
            messages::tell(style, actor(inv), "soulboard.hidden", &back);
        }
        (false, true) => {
            messages::tell(style, actor(inv), "soulboard.other.shown", &[word(&name)]);
        }
        (false, false) => {
            messages::tell(style, actor(inv), "soulboard.other.hidden", &[word(&name)]);
        }
    }
    Ok(1)
}

/// The words `on` and `off` below `node`.
fn switches(mut node: Node, named: bool) -> Node {
    for (text, on) in [("on", true), ("off", false)] {
        node = node.then(
            Node::literal(text).executes(move |this, _, inv| run(this, inv, named, Some(on))),
        );
    }
    node
}

pub fn node() -> Node {
    let other = Node::argument("player", ArgType::Player)
        .requires(permissions::TOGGLE_OTHER)
        .executes(|this, _, inv| run(this, inv, true, None));
    let toggle = Node::literal("toggle")
        .requires(permissions::TOGGLE)
        .executes(|this, _, inv| run(this, inv, false, None));
    switches(toggle, false).then(switches(other, true))
}
