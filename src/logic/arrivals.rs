//! Who is counted as online. A new player is listed before the join handlers ran, so a vanish
//! plugin may not have hidden them yet: they count a moment later.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// A few updates of the boards.
pub const HOLD: Duration = Duration::from_millis(500);

/// When each player counts from.
#[derive(Debug, Default)]
pub struct Arrivals(HashMap<u128, Instant>);

impl Arrivals {
    pub fn joined(&mut self, player: u128, now: Instant) {
        self.0.insert(player, now + HOLD);
    }

    /// A player who was there before the plugin.
    pub fn present(&mut self, player: u128, now: Instant) {
        self.0.insert(player, now);
    }

    pub fn left(&mut self, player: u128) {
        self.0.remove(&player);
    }

    pub fn counts(&self, player: u128, now: Instant) -> bool {
        self.0.get(&player).is_some_and(|from| now >= *from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_player_counts_a_moment_later() {
        let mut arrivals = Arrivals::default();
        let now = Instant::now();
        assert!(!arrivals.counts(1, now));
        arrivals.joined(1, now);
        arrivals.present(2, now);
        assert!(!arrivals.counts(1, now));
        assert!(arrivals.counts(2, now));
        assert!(arrivals.counts(1, now + HOLD));
        arrivals.left(1);
        assert!(!arrivals.counts(1, now + HOLD));
    }
}
