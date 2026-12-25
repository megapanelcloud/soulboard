//! The players counted as online, gathered once in a while for all boards, so that each reader
//! only takes off the few hidden from them.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a count is used: a few updates of the boards.
pub const KEPT: Duration = Duration::from_millis(250);

/// Something gathered lately.
#[derive(Debug)]
pub struct Recent<T>(Option<(Instant, Arc<T>)>);

impl<T> Default for Recent<T> {
    fn default() -> Self {
        Recent(None)
    }
}

impl<T> Recent<T> {
    pub fn get(&self, now: Instant) -> Option<Arc<T>> {
        let (at, kept) = self.0.as_ref()?;
        (now.saturating_duration_since(*at) < KEPT).then(|| Arc::clone(kept))
    }

    pub fn keep(&mut self, value: T, now: Instant) -> Arc<T> {
        let value = Arc::new(value);
        self.0 = Some((now, Arc::clone(&value)));
        value
    }
}

/// How many of `crowd` a reader counts: not those hidden from them, and always themselves, also
/// when the count was taken before they arrived.
pub fn seen(crowd: Option<&HashSet<u128>>, reader: u128, hidden: &[u128]) -> usize {
    let Some(crowd) = crowd else {
        return 1;
    };
    let unseen = hidden
        .iter()
        .filter(|id| **id != reader && crowd.contains(id))
        .count();
    crowd.len() - unseen + usize::from(!crowd.contains(&reader))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_hidden_off_and_counts_the_reader() {
        let crowd: HashSet<u128> = [1, 2, 3].into();
        assert_eq!(seen(Some(&crowd), 1, &[]), 3);
        // Hidden ones who are not in the count take nothing off.
        assert_eq!(seen(Some(&crowd), 1, &[2, 9]), 2);
        assert_eq!(seen(Some(&crowd), 4, &[1]), 3);
        // A world nobody was counted in yet.
        assert_eq!(seen(None, 1, &[2]), 1);
    }

    #[test]
    fn keeps_a_count_for_a_moment() {
        let mut recent = Recent::default();
        let now = Instant::now();
        assert!(recent.get(now).is_none());
        recent.keep(7, now);
        assert_eq!(recent.get(now + KEPT / 2).as_deref(), Some(&7));
        assert!(recent.get(now + KEPT).is_none());
    }
}
