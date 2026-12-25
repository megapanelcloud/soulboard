//! Watches the fetches of one name, to tell the admin once that it is slow and once that it is
//! stuck.

use std::time::{Duration, Instant};

/// A provider answers from memory; a call this long is worth a warning.
pub const SLOW: Duration = Duration::from_millis(50);
/// A call that has not come back after this long counts as stuck.
pub const STUCK: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub struct Watch {
    /// When the call under way began.
    since: Option<Instant>,
    told_slow: bool,
    told_stuck: bool,
}

impl Watch {
    pub fn start(&mut self, now: Instant) {
        self.since = Some(now);
    }

    /// The call came back: how long it took, when that is to be reported.
    pub fn finish(&mut self, now: Instant) -> Option<Duration> {
        let since = self.since.take()?;
        report(
            &mut self.told_slow,
            now.saturating_duration_since(since),
            SLOW,
        )
    }

    /// The call under way, when it is to be reported as not coming back.
    pub fn stuck(&mut self, now: Instant) -> Option<Duration> {
        let since = self.since?;
        report(
            &mut self.told_stuck,
            now.saturating_duration_since(since),
            STUCK,
        )
    }
}

fn report(told: &mut bool, took: Duration, limit: Duration) -> Option<Duration> {
    let report = !*told && took >= limit;
    *told |= report;
    report.then_some(took)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_a_slow_call_once() {
        let mut watch = Watch::default();
        let now = Instant::now();
        watch.start(now);
        assert_eq!(watch.finish(now + SLOW / 2), None);
        watch.start(now);
        assert_eq!(watch.finish(now + SLOW), Some(SLOW));
        watch.start(now);
        assert_eq!(watch.finish(now + STUCK), None);
    }

    #[test]
    fn reports_a_slow_name_again_when_it_gets_stuck() {
        let mut watch = Watch::default();
        let now = Instant::now();
        watch.start(now);
        assert_eq!(watch.finish(now + SLOW), Some(SLOW));
        watch.start(now);
        assert_eq!(watch.stuck(now + STUCK), Some(STUCK));
    }

    #[test]
    fn reports_a_call_that_does_not_come_back_once() {
        let mut watch = Watch::default();
        let now = Instant::now();
        assert_eq!(watch.stuck(now + STUCK), None);
        watch.start(now);
        assert_eq!(watch.stuck(now + SLOW), None);
        assert_eq!(watch.stuck(now + STUCK), Some(STUCK));
        assert_eq!(watch.stuck(now + STUCK), None);
        // It did come back: that it is slow is news.
        assert_eq!(watch.finish(now + STUCK * 2), Some(STUCK * 2));
    }
}
