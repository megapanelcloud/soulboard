//! Asks other plugins and the economy for values on threads of its own, one for each name. A
//! slow or stuck answer then holds up neither the tick, nor the server's background threads,
//! which all plugins share, nor any other value.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use soulshale_plugin::prelude::*;
use soulshale_plugin::services::{self, Economy};

use crate::app::lock;
use crate::logic::watch::Watch;
use crate::session::Link;

/// How long stopping waits for calls that are under way.
const WAIT: Duration = Duration::from_secs(1);

struct Job {
    player: Uuid,
    link: Weak<Link>,
}

/// The thread of one name and the players waiting for it.
struct Lane {
    jobs: Sender<Job>,
    watch: Arc<Mutex<Watch>>,
    thread: JoinHandle<()>,
}

#[derive(Default)]
pub struct Lookups {
    lanes: Mutex<HashMap<String, Lane>>,
    stopping: Arc<AtomicBool>,
}

impl Lookups {
    /// Fetches what the player's board asked for and no fetch is under way for.
    pub fn request(&self, player: Uuid, link: &Arc<Link>) {
        if self.stopping.load(Ordering::SeqCst) {
            return;
        }
        let names = lock(&link.answers).take();
        let mut warnings = Vec::new();
        let mut lanes = lock(&self.lanes);
        let now = Instant::now();
        for (name, lane) in lanes.iter() {
            if let Some(took) = lock(&lane.watch).stuck(now) {
                warnings.push(format!(
                    "{} has not answered for {} s; its lines keep the last value",
                    written(name),
                    took.as_secs()
                ));
            }
        }
        for name in names {
            let job = Job {
                player,
                link: Arc::downgrade(link),
            };
            if let Err(e) = self.hand_over(&mut lanes, &name, job) {
                lock(&link.answers).failed(&name);
                warnings.push(format!("could not fetch {}: {e}", written(&name)));
            }
        }
        drop(lanes);
        for warning in warnings {
            soulshale_plugin::warn!("{warning}");
        }
    }

    fn hand_over(
        &self,
        lanes: &mut HashMap<String, Lane>,
        name: &str,
        job: Job,
    ) -> std::result::Result<(), String> {
        if lanes.get(name).is_none_or(|lane| lane.thread.is_finished()) {
            let lane = self.open(name).map_err(|e| e.to_string())?;
            lanes.insert(name.to_owned(), lane);
        }
        let lane = lanes.get(name).ok_or("its thread is gone")?;
        lane.jobs.send(job).map_err(|_| "its thread is gone".into())
    }

    fn open(&self, name: &str) -> std::io::Result<Lane> {
        let (jobs, queue) = mpsc::channel();
        let watch = Arc::new(Mutex::new(Watch::default()));
        let (name, seen) = (name.to_owned(), Arc::clone(&watch));
        let stopping = Arc::clone(&self.stopping);
        let thread = thread::Builder::new()
            .name("soulboard-fetch".into())
            .spawn(move || serve(&name, &queue, &seen, &stopping))?;
        Ok(Lane {
            jobs,
            watch,
            thread,
        })
    }

    /// Ends the threads. One inside a call that does not come back is left behind: when it does,
    /// the thread sees that the plugin stopped and ends without calling the server. The server
    /// never unloads a library, so the code it returns into stays.
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        let lanes = std::mem::take(&mut *lock(&self.lanes));
        // Dropping the senders ends the threads that wait for work.
        let threads: Vec<_> = lanes.into_values().map(|lane| lane.thread).collect();
        let end = Instant::now() + WAIT;
        while !threads.iter().all(JoinHandle::is_finished) && Instant::now() < end {
            thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The thread of one name: serves the players in turn.
fn serve(name: &str, queue: &Receiver<Job>, watch: &Mutex<Watch>, stopping: &AtomicBool) {
    for job in queue {
        if stopping.load(Ordering::SeqCst) {
            return;
        }
        // One who left needs nothing.
        if job.link.strong_count() == 0 {
            continue;
        }
        lock(watch).start(Instant::now());
        let answer = if name == "money" {
            money(job.player)
        } else {
            provided(job.player, name)
        };
        if stopping.load(Ordering::SeqCst) {
            return;
        }
        let slow = lock(watch).finish(Instant::now());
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

fn money(player: Uuid) -> Option<String> {
    if !Economy::available() {
        return None;
    }
    // Without an account yet, a player has nothing.
    let balance = Economy::balance(player, "").unwrap_or(0.0);
    Economy::format("", balance).ok()
}

/// The server's placeholder providers, such as soulshale-placeholders or SoulBasics.
fn provided(player: Uuid, name: &str) -> Option<String> {
    let written = written(name);
    let value = services::resolve_placeholders(Some(player), &written).ok()?;
    (value != written).then_some(value)
}
