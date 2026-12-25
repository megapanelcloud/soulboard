//! `/sb force`, `/sb info` and `/sb reload`.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Invocation, scheduler};

use super::{Node, actor, name_of, target, word};
use crate::SoulBoard;
use crate::app::{App, Setup, lock};
use crate::messages::{self, Actor, Arg};
use crate::permissions;
use crate::session::{self, Link};

fn link(app: &App, player: Uuid) -> Option<Arc<Link>> {
    let sessions = lock(&app.sessions);
    sessions.get(&player.to_u128()).map(|s| Arc::clone(&s.link))
}

fn run_force(this: &SoulBoard, inv: &Invocation<'_>, named: bool) -> Result<i32> {
    let Some(player) = target(this, inv, named)? else {
        return Ok(0);
    };
    let setup = this.app.setup();
    let style = &setup.settings.style;
    let wanted = inv.string("board").unwrap_or_default();
    let board = setup.book.find(wanted);
    if board.is_none() && !wanted.eq_ignore_ascii_case("none") {
        let args = [word(wanted)];
        messages::fail(style, actor(inv), "soulboard.error.no-board", &args);
        return Ok(0);
    }
    let Some(link) = link(&this.app, player) else {
        messages::fail(style, actor(inv), "soulboard.error.old-client", &[]);
        return Ok(0);
    };
    lock(&link.forced).clone_from(&board.map(|b| b.name.clone()));
    link.changed.store(true, Ordering::SeqCst);
    let name = name_of(player);
    match board {
        Some(board) => {
            let args = [word(&name), word(&board.name)];
            messages::tell(style, actor(inv), "soulboard.force.set", &args);
            if this.app.store.hidden(player.to_u128()) {
                messages::tell(style, actor(inv), "soulboard.force.off", &[]);
            } else if !board.rules.0.is_empty() {
                messages::tell(style, actor(inv), "soulboard.force.conditions", &[]);
            }
        }
        None => {
            let args = [word(&name)];
            messages::tell(style, actor(inv), "soulboard.force.cleared", &args);
        }
    }
    Ok(1)
}

pub fn force() -> Node {
    let board = Node::argument("board", ArgType::Word)
        .suggests(|this, _, request| {
            let setup = this.app.setup();
            let typed = request.remaining().to_lowercase();
            let names = setup.book.boards.iter().map(|b| b.name.clone());
            Ok(names
                .chain(["none".to_owned()])
                .filter(|name| name.to_lowercase().starts_with(&typed))
                .collect())
        })
        .executes(|this, _, inv| run_force(this, inv, false))
        .then(
            Node::argument("player", ArgType::Player)
                .requires(permissions::FORCE_OTHER)
                .executes(|this, _, inv| run_force(this, inv, true)),
        );
    Node::literal("force")
        .requires(permissions::FORCE)
        .then(board)
}

fn run_info(this: &SoulBoard, inv: &Invocation<'_>, named: bool) -> Result<i32> {
    let Some(player) = target(this, inv, named)? else {
        return Ok(0);
    };
    let link = link(&this.app, player);
    let shown = link.as_ref().and_then(|l| lock(&l.shown).clone());
    let forced = link.as_ref().and_then(|l| lock(&l.forced).clone());
    let hidden = this.app.store.hidden(player.to_u128());
    let name = name_of(player);
    fn or_none(value: Option<&String>) -> Arg<'_> {
        match value {
            Some(value) => Arg::Word(value),
            None => Arg::Key("soulboard.none"),
        }
    }
    let hidden = Arg::Key(if hidden {
        "soulboard.yes"
    } else {
        "soulboard.no"
    });
    let setup = this.app.setup();
    let style = &setup.settings.style;
    let lines = [
        ("soulboard.info.title", word(&name)),
        ("soulboard.info.board", or_none(shown.as_ref())),
        ("soulboard.info.forced", or_none(forced.as_ref())),
        ("soulboard.info.hidden", hidden),
    ];
    for (i, (key, arg)) in lines.into_iter().enumerate() {
        match actor(inv) {
            Actor::Player(id) => {
                let mut line = messages::line(style, key, &[arg], &style.text);
                if i == 0 {
                    line = messages::prefixed(style, line);
                }
                // The sender may have left meanwhile.
                let _ = Player::new(id).send(line);
            }
            Actor::Console => messages::tell(style, Actor::Console, key, &[arg]),
        }
    }
    Ok(1)
}

pub fn info() -> Node {
    Node::literal("info")
        .requires(permissions::INFO)
        .executes(|this, _, inv| run_info(this, inv, false))
        .then(
            Node::argument("player", ArgType::Player)
                .requires(permissions::INFO_OTHER)
                .executes(|this, _, inv| run_info(this, inv, true)),
        )
}

/// Reads the files on a background thread; the old ones stay when the new cannot be read.
fn reload(app: &Arc<App>, sender: Actor) {
    let old = app.setup();
    match Setup::read() {
        Ok((setup, warnings)) => {
            for warning in &warnings {
                soulshale_plugin::warn!("{warning}");
            }
            let boards = setup.book.boards.len().to_string();
            let style = setup.settings.style.clone();
            let speed = setup.settings.update_ticks != old.settings.update_ticks;
            app.replace(setup);
            if speed {
                restart(app);
            }
            let problems = warnings.len().to_string();
            if warnings.is_empty() {
                let args = [word(&boards)];
                messages::tell(&style, sender, "soulboard.reload.done", &args);
            } else {
                let args = [word(&boards), word(&problems)];
                messages::fail(&style, sender, "soulboard.reload.warnings", &args);
            }
        }
        Err(e) => {
            soulshale_plugin::error!("reload failed: {e}");
            let style = &old.settings.style;
            messages::fail(style, sender, "soulboard.reload.failed", &[word(&e)]);
        }
    }
}

/// Gives every player's task the new update rate.
fn restart(app: &Arc<App>) {
    let players: Vec<u128> = lock(&app.sessions).keys().copied().collect();
    for player in players {
        session::start(app, Uuid::from_u128(player));
    }
}

pub fn reload_command() -> Node {
    Node::literal("reload")
        .requires(permissions::RELOAD)
        .executes(|this, _, inv| {
            let app = Arc::clone(&this.app);
            let sender = actor(inv);
            let style = &app.setup().settings.style;
            messages::tell(style, sender, "soulboard.reload.start", &[]);
            scheduler::run_async(move || reload(&app, sender))?;
            Ok(1)
        })
}
