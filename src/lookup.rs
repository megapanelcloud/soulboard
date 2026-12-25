//! Asks other plugins and the economy for values on threads of its own, one for each name. A
//! slow or stuck answer then holds up neither the tick, nor the server's background threads,
//! which all plugins share, nor any other value.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use soulshale_plugin::prelude::*;
use soulshale_plugin::services::{self, Economy};

use crate::app::lock;
use crate::logic::queue::Queue;
use crate::logic::template;
use crate::logic::watch::Watch;
use crate::session::Link;

/// How long stopping waits for calls that are under way.
const WAIT: Duration = Duration::from_secs(1);
/// Threads at most, counting dropped ones that still sit in a call.
const MOST: usize = 64;
/// Dropped threads of one name that may sit in a call, so that one stuck provider cannot take
/// all the threads through reload after reload.
const MOST_LEFT: usize = 4;

struct Job {
    player: Uuid,
    link: Weak<Link>,
}

/// What a thread shares with those who hand it work.
#[derive(Default)]
struct Shared {
    jobs: Mutex<Queue<Job>>,
    wake: Condvar,
    /// Dropped by a reload or the stop of the plugin: the thread makes no further call.
    closed: AtomicBool,
    watch: Mutex<Watch>,
}

impl Shared {
    fn push(&self, job: Job, first: bool) {
        lock(&self.jobs).push(job.player.to_u128(), job, first);
        self.wake.notify_one();
    }

    fn close(&self) {
        // Under the lock, so that a thread about to wait cannot miss it.
        let jobs = lock(&self.jobs);
        self.closed.store(true, Ordering::SeqCst);
        drop(jobs);
        self.wake.notify_one();
    }

    fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// Waits for the next job; `None` once closed.
    fn next(&self) -> Option<Job> {
        let mut jobs = lock(&self.jobs);
        while !self.closed() {
            if let Some(job) = jobs.pop() {
                return Some(job);
            }
            jobs = self.wake.wait(jobs).unwrap_or_else(PoisonError::into_inner);
        }
        None
    }
}

/// The thread of one name.
struct Lane {
    shared: Arc<Shared>,
    thread: JoinHandle<()>,
}

#[derive(Default)]
struct Threads {
    lanes: HashMap<String, Lane>,
    /// Dropped ones that have not ended, with their names.
    dropped: Vec<(String, JoinHandle<()>)>,
    /// Counts the drops: what was handed over before the last one never comes back.
    round: u64,
    /// Said once per round that there are no more threads.
    told_full: bool,
    stopped: bool,
}

impl Threads {
    /// The lane of `name`, opened if needed; `None` when there are threads enough, in all or
    /// of this name.
    fn lane(&mut self, name: &str) -> std::io::Result<Option<&Lane>> {
        if self
            .lanes
            .get(name)
            .is_none_or(|lane| lane.thread.is_finished())
        {
            self.lanes.retain(|_, lane| !lane.thread.is_finished());
            self.dropped.retain(|(_, thread)| !thread.is_finished());
            let left = self.dropped.iter().filter(|(of, _)| of == name).count();
            if left >= MOST_LEFT || self.lanes.len() + self.dropped.len() >= MOST {
                return Ok(None);
            }
            self.lanes.insert(name.to_owned(), open(name)?);
        }
        Ok(self.lanes.get(name))
    }

    /// Ends every thread; one inside a call ends when that comes back.
    fn drop_all(&mut self) {
        for (name, lane) in self.lanes.drain() {
            lane.shared.close();
            self.dropped.push((name, lane.thread));
        }
        self.dropped.retain(|(_, thread)| !thread.is_finished());
        self.round += 1;
        self.told_full = false;
    }
}

fn open(name: &str) -> std::io::Result<Lane> {
    let shared = Arc::new(Shared::default());
    let (name, work) = (name.to_owned(), Arc::clone(&shared));
    let thread = thread::Builder::new()
        .name("soulboard-fetch".into())
        .spawn(move || serve(&name, &work))?;
    Ok(Lane { shared, thread })
}

#[derive(Default)]
pub struct Lookups {
    threads: Mutex<Threads>,
}

impl Lookups {
    /// Fetches what the player's board asked for and no fetch is under way for.
    pub fn request(&self, player: Uuid, link: &Arc<Link>) {
        // Most updates ask for nothing and need not meet at the lock below.
        if lock(&link.answers).nothing_wanted() {
            return;
        }
        let mut threads = lock(&self.threads);
        if threads.stopped {
            return;
        }
        let mut warnings = Vec::new();
        let now = Instant::now();
        for (name, lane) in &threads.lanes {
            if let Some(took) = lock(&lane.shared.watch).stuck(now) {
                warnings.push(format!(
                    "{} has not answered for {} s; its lines keep the last value",
                    written(name),
                    took.as_secs()
                ));
            }
        }
        let names = lock(&link.answers).take(threads.round);
        for (name, first) in names {
            match threads.lane(&name) {
                Ok(Some(lane)) => {
                    let link = Arc::downgrade(link);
                    lane.shared.push(Job { player, link }, first);
                    continue;
                }
                Ok(None) => {
                    if !std::mem::replace(&mut threads.told_full, true) {
                        warnings.push(format!(
                            "no thread is free to fetch {}: too many calls have not come back, \
                             or the boards use more than {MOST} values of other plugins",
                            written(&name)
                        ));
                    }
                }
                Err(e) => warnings.push(format!("could not fetch {}: {e}", written(&name))),
            }
            lock(&link.answers).failed(&name);
        }
        drop(threads);
        for warning in warnings {
            soulshale_plugin::warn!("{warning}");
        }
    }

    /// Drops the threads of all names, after the boards were read again: names may be gone, and
    /// a stuck provider may answer a new call. What is still wanted gets a new thread.
    pub fn renew(&self) {
        lock(&self.threads).drop_all();
    }

    /// Ends the threads. One inside a call that does not come back is left behind: when it does,
    /// the thread sees that it was closed and ends without calling the server again. The server
    /// never unloads a library, so the code it returns into stays.
    pub fn stop(&self) {
        let mut threads = lock(&self.threads);
        threads.stopped = true;
        threads.drop_all();
        let left = std::mem::take(&mut threads.dropped);
        drop(threads);
        let end = Instant::now() + WAIT;
        while !left.iter().all(|(_, thread)| thread.is_finished()) && Instant::now() < end {
            thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The thread of one name: serves the players in turn.
fn serve(name: &str, shared: &Shared) {
    while let Some(job) = shared.next() {
        // One who left needs nothing.
        if job.link.strong_count() == 0 {
            continue;
        }
        lock(&shared.watch).start(Instant::now());
        let answer = if name == "money" {
            money(job.player, shared)
        } else {
            provided(job.player, name)
        };
        if shared.closed() {
            return;
        }
        let answer = answer.map(template::shorten);
        let slow = lock(&shared.watch).finish(Instant::now());
        // Lines and rules that waited for it are looked at right away.
        if let Some(link) = job.link.upgrade()
            && lock(&link.answers).store(name, answer)
        {
            link.changed.store(true, Ordering::SeqCst);
        }
        if let Some(took) = slow {
            soulshale_plugin::warn!(
                "{} took {} ms to answer; it updates late on the boards",
                written(name),
                took.as_millis()
            );
        }
    }
}

fn written(name: &str) -> String {
    format!("%{name}%")
}

fn money(player: Uuid, shared: &Shared) -> Option<String> {
    if !Economy::available() {
        return None;
    }
    // Without an account yet, a player has nothing.
    let balance = Economy::balance(player, "").unwrap_or(0.0);
    // The balance may come back after the plugin stopped.
    if shared.closed() {
        return None;
    }
    Economy::format("", balance).ok()
}

/// The server's placeholder providers, such as soulshale-placeholders or SoulBasics.
fn provided(player: Uuid, name: &str) -> Option<String> {
    let written = written(name);
    let value = services::resolve_placeholders(Some(player), &written).ok()?;
    (value != written).then_some(value)
}
