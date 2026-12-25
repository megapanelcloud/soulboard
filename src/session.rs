//! One task per player, on the thread of the player's world: renders the board and sends what
//! changed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, TryLockError};
use std::time::Instant;

use soulshale_plugin::ErrorCode;
use soulshale_plugin::prelude::*;
use soulshale_plugin::scheduler::{self, TaskId};

use crate::app::{App, lock};
use crate::logic::answers::Answers;
use crate::logic::diff::{self, Change};
use crate::logic::sidebar::Sidebar;
use crate::logic::view::{self, Renderer, Shown};
use crate::packets;
use crate::values::Viewer;

/// The first protocol with line texts of their own in the sidebar (1.20.3). Older clients
/// would see internal names instead, so they get no board.
const OLDEST_PROTOCOL: i32 = 765;
/// Ticks after a join before the first board, so the server's own scoreboard goes first.
const JOIN_DELAY: u64 = 10;
/// Ticks a board that appears or changes waits at most for values of other plugins, so it
/// appears complete.
const APPEAR_WAIT: u64 = 20;

#[derive(Default)]
struct State {
    /// What the client shows.
    sent: Option<Shown>,
    renderer: Renderer,
    board: Option<String>,
    /// Ticks since the board was chosen.
    since_choice: u64,
    /// Ticks a new board has waited for values.
    waited: u64,
    generation: u64,
    /// The last update ran to its end, so nothing is left to do until something is due.
    settled: bool,
}

/// What other parts tell a player's task and ask of it.
#[derive(Default)]
pub struct Link {
    /// The client started over and shows nothing any more.
    pub lost: AtomicBool,
    /// Ask the rules again at once.
    pub changed: AtomicBool,
    /// The board `/sb force` chose.
    pub forced: Mutex<Option<String>>,
    /// The name of the board shown now.
    pub shown: Mutex<Option<String>>,
    /// What the client's sidebar holds besides the board.
    pub sidebar: Mutex<Sidebar>,
    /// Values of other plugins, fetched in the background.
    pub answers: Mutex<Answers>,
    state: Mutex<State>,
}

pub struct Session {
    pub link: Arc<Link>,
    task: Option<TaskId>,
}

impl Session {
    pub fn cancel(&mut self) {
        cancel(self.task.take());
    }
}

fn cancel(task: Option<TaskId>) {
    if let Some(task) = task {
        // The task may have ended with the player.
        let _ = task.cancel();
    }
}

fn supported(player: Uuid) -> bool {
    let mut protocol = None;
    let asked = Player::new(player).client(|c| protocol = Some(c.protocol));
    asked.is_ok() && protocol.is_some_and(|p| p >= OLDEST_PROTOCOL)
}

fn schedule(app: &Arc<App>, link: &Arc<Link>, player: Uuid, delay: u64) -> Option<TaskId> {
    let every = app.setup().settings.update_ticks;
    let (app, link) = (Arc::clone(app), Arc::clone(link));
    let task = scheduler::owner_of_entity(player).and_then(|owner| {
        scheduler::every(owner, delay, every, move |ctx| {
            gone_is_fine(update(ctx, &app, &link, player, every))
        })
    });
    task.map_err(|e| {
        // A player who is leaving needs none.
        if e.code() != ErrorCode::NotFound {
            soulshale_plugin::warn!("could not start a board: {e}");
        }
    })
    .ok()
}

/// Starts or restarts the board of a player.
pub fn start(app: &Arc<App>, player: Uuid) {
    if !supported(player) {
        return;
    }
    let mut sessions = lock(&app.sessions);
    let old = sessions.get_mut(&player.to_u128());
    let old = old.map(|session| (session.task.take(), Arc::clone(&session.link)));
    drop(sessions);
    let link = old.map(|(task, link)| {
        cancel(task);
        link
    });
    let delay = if link.is_some() { 1 } else { JOIN_DELAY };
    let link = link.unwrap_or_default();
    link.changed.store(true, Ordering::SeqCst);
    let task = schedule(app, &link, player, delay);
    let mut sessions = lock(&app.sessions);
    sessions.insert(player.to_u128(), Session { link, task });
}

/// Starts the boards of players who are online already, after the plugin was switched on again.
/// Their clients may still hold the objective of the earlier copy.
pub fn start_online(app: &Arc<App>) -> Result<()> {
    for player in Player::online()? {
        let id = player.uuid();
        lock(&app.arrivals).present(id.to_u128(), Instant::now());
        if supported(id) {
            // One who is leaving must not keep the others from their boards.
            if let Err(e) = gone_is_fine(app.packets.send(id, &[Change::Destroy])) {
                soulshale_plugin::warn!("could not take an old board away: {e}");
            }
            start(app, id);
        }
    }
    Ok(())
}

pub fn stop(app: &App, player: Uuid) {
    let session = lock(&app.sessions).remove(&player.to_u128());
    if let Some(mut session) = session {
        session.cancel();
    }
}

/// Takes every board away, when the plugin stops.
pub fn stop_all(app: &App) {
    let sessions = std::mem::take(&mut *lock(&app.sessions));
    for (player, mut session) in sessions {
        session.cancel();
        if lock(&session.link.shown).is_some() {
            // The player may have left meanwhile.
            let id = Uuid::from_u128(player);
            let _ = app.packets.send(id, &[Change::Destroy]);
            let _ = restore(&session.link, id);
        }
    }
}

/// Shows the server's own sidebar again where the board stood, unless something else does.
fn restore(link: &Link, player: Uuid) -> Result<()> {
    if lock(&link.sidebar).taken() {
        return Ok(());
    }
    packets::restore_sidebar(player, &link.sidebar)
}

/// A player who is leaving is no error: the task ends with them.
fn gone_is_fine(result: Result<()>) -> Result<()> {
    match result {
        Err(e) if e.code() == ErrorCode::NotFound => Ok(()),
        result => result,
    }
}

fn update(ctx: &Ctx<'_>, app: &Arc<App>, link: &Arc<Link>, player: Uuid, ticks: u64) -> Result<()> {
    if app.stopping.load(Ordering::SeqCst) {
        return Ok(());
    }
    // Only this player's task takes the state, and a restarted one never waits for the old.
    let mut state = match link.state.try_lock() {
        Ok(state) => state,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return Ok(()),
    };
    let lost = link.lost.swap(false, Ordering::SeqCst);
    if lost {
        state.sent = None;
    }
    let generation = app.generation();
    let mut now = link.changed.swap(false, Ordering::SeqCst) || lost;
    if state.generation != generation {
        state.generation = generation;
        state.renderer = Renderer::default();
        now = true;
    }
    state.since_choice += ticks;
    state.renderer.advance(ticks);
    let again = lock(&link.sidebar).reclaim();
    if !now && !again && state.settled && !due(app, &state) {
        return Ok(());
    }
    state.settled = false;
    let (shown, waiting) = if app.store.hidden(player.to_u128()) {
        // Nothing to choose until the next check.
        state.since_choice = 0;
        (None, false)
    } else {
        look(ctx, app, link, player, &mut state, now)?
    };
    app.lookups.request(player, link);
    let board = shown.as_ref().and(state.board.clone());
    // What the client shows stays while another board still lacks values.
    let appears = state.sent.is_none() || *lock(&link.shown) != board;
    if waiting && appears && state.waited < APPEAR_WAIT {
        state.waited += ticks;
        // The look at the sidebar is used up.
        if again && state.sent.is_some() {
            app.packets.send(player, &[Change::Display])?;
            lock(&link.sidebar).shows(packets::OBJECTIVE, packets::OBJECTIVE);
        }
        return Ok(());
    }
    state.waited = 0;
    let changes = diff::changes(state.sent.as_ref(), shown.as_ref(), again);
    app.packets.send(player, &changes)?;
    if changes.contains(&Change::Display) {
        lock(&link.sidebar).shows(packets::OBJECTIVE, packets::OBJECTIVE);
    }
    if state.sent.is_some() && shown.is_none() {
        // Time stands still for a board nobody sees; the next one starts over.
        state.renderer = Renderer::default();
        lock(&link.answers).expire();
        restore(link, player)?;
    }
    *lock(&link.shown) = board;
    state.sent = shown;
    state.settled = true;
    Ok(())
}

/// Whether the rules that choose the board, or something on it, are to be looked at again.
fn due(app: &App, state: &State) -> bool {
    let setup = app.setup();
    let every = setup.settings.check_ticks;
    let board = state.board.as_deref().and_then(|n| setup.book.find(n));
    // A hidden or missing board only waits for the next choice.
    state.since_choice >= every
        || state.sent.is_some() && board.is_some_and(|b| state.renderer.due(b, every))
}

/// Chooses the player's board and fills it in; `true` when values are still on their way.
fn look(
    ctx: &Ctx<'_>,
    app: &App,
    link: &Link,
    player: Uuid,
    state: &mut State,
    now: bool,
) -> Result<(Option<Shown>, bool)> {
    let setup = app.setup();
    let settings = &setup.settings;
    let mut viewer = Viewer::new(ctx, app, link, player);
    // Choosing asks the rules of boards, so it runs as often as the rules of lines.
    let board = if now || state.since_choice >= settings.check_ticks {
        state.since_choice = 0;
        let forced = lock(&link.forced).clone();
        let dimension = viewer.dimension()?;
        view::choose(
            &setup.book,
            &settings.worlds,
            &dimension,
            forced.as_deref(),
            &mut viewer,
        )
    } else {
        state
            .board
            .as_deref()
            .and_then(|name| setup.book.find(name))
    };
    let name = board.map(|b| b.name.clone());
    if name != state.board {
        state.board = name;
        state.renderer = Renderer::default();
        lock(&link.answers).expire();
    }
    viewer.show();
    let shown = board.map(|board| {
        let (shown, missing) =
            state
                .renderer
                .show(&setup.book, board, settings.check_ticks, now, &mut viewer);
        app.report_missing(&board.name, missing);
        shown
    });
    Ok((shown, viewer.waiting()))
}
