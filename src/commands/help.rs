//! `/sb help`: the commands the sender may use; a click types one into the chat.

use soulshale_plugin::prelude::*;
use soulshale_plugin::{ClickEvent, HoverEvent};

use crate::SoulBoard;
use crate::config::Style;
use crate::messages::{self, Actor, color, english};
use crate::permissions;

/// Command name, usage, what a click types, permission.
const LINES: [(&str, &str, &str, &str); 4] = [
    (
        "toggle",
        "/sb toggle [on|off]",
        "/sb toggle",
        permissions::TOGGLE,
    ),
    (
        "force",
        "/sb force <board|none> [player]",
        "/sb force ",
        permissions::FORCE,
    ),
    ("info", "/sb info [player]", "/sb info", permissions::INFO),
    ("reload", "/sb reload", "/sb reload", permissions::RELOAD),
];

fn component(style: &Style, name: &str, usage: &str, typed: &str) -> Component {
    let text = color(&style.text);
    Component::text("  ")
        .append(Component::text(usage).color(color(&style.accent)))
        .append(Component::text("  "))
        .append(Component::translatable(format!("soulboard.help.{name}.about")).color(text))
        .click(ClickEvent::SuggestCommand(typed.to_owned()))
        .hover(HoverEvent::text(
            Component::translatable("soulboard.help.click").color(text),
        ))
}

pub fn send(this: &SoulBoard, actor: Actor) {
    let setup = this.app.setup();
    let style = &setup.settings.style;
    match actor {
        Actor::Console => {
            for (name, usage, _, _) in LINES {
                let about = english(&format!("soulboard.help.{name}.about"));
                soulshale_plugin::info!("{usage}: {about}");
            }
        }
        Actor::Player(id) => {
            let player = Player::new(id);
            let title = Component::translatable("soulboard.help.title").color(color(&style.value));
            // The player may have left meanwhile.
            let _ = player.send(messages::prefixed(style, title));
            for (name, usage, typed, node) in LINES {
                if player.has_permission(node).unwrap_or(false) {
                    let _ = player.send(component(style, name, usage, typed));
                }
            }
        }
    }
}
