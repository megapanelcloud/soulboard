//! What a client's sidebar holds besides the plugin's own objective, as its packets tell. The
//! server does not say "empty" when a sidebar is cleared: it takes the objective away.

#[derive(Debug, Default)]
pub struct Sidebar {
    /// Somebody else's objective in the sidebar.
    other: Option<String>,
    /// The objective last taken from the client; showing it again shows nothing.
    removed: Option<String>,
    /// Somebody else's objective that stood there last and that the client still has.
    before: Option<String>,
    emptied: Option<Emptied>,
}

/// An emptied sidebar is taken back one look later: whoever swaps their objective empties it
/// first and shows the new one right after.
#[derive(Clone, Copy, Debug)]
enum Emptied {
    Now,
    SeenBefore,
}

impl Sidebar {
    /// The client is told to show `objective` there, or nothing when empty.
    pub fn shows(&mut self, objective: &str, own: &str) {
        let empty = objective.is_empty() || self.removed.as_deref() == Some(objective);
        self.other = (!empty && objective != own).then(|| objective.to_owned());
        if empty {
            self.before = None;
        } else if objective != own {
            self.before.clone_from(&self.other);
        }
        self.emptied = empty.then(|| self.emptied.unwrap_or(Emptied::Now));
    }

    /// The client is told to forget somebody else's `objective`; the sidebar is empty when it
    /// stood there.
    pub fn removes(&mut self, objective: &str) {
        self.removed = Some(objective.to_owned());
        if self.before.as_deref() == Some(objective) {
            self.before = None;
        }
        if self.other.as_deref() == Some(objective) {
            self.other = None;
            self.emptied = Some(Emptied::Now);
        }
    }

    /// Asked once per update: whether to put the board back now, which is at the second look at
    /// a sidebar that stayed empty.
    pub fn reclaim(&mut self) -> bool {
        let (next, reclaim) = match self.emptied {
            Some(Emptied::Now) => (Some(Emptied::SeenBefore), false),
            Some(Emptied::SeenBefore) => (None, true),
            None => (None, false),
        };
        self.emptied = next;
        reclaim
    }

    pub fn adds(&mut self, objective: &str) {
        if self.removed.as_deref() == Some(objective) {
            self.removed = None;
        }
    }

    /// Whether somebody else's objective stands there.
    pub fn taken(&self) -> bool {
        self.other.is_some()
    }

    /// The objective to show again when the own one goes.
    pub fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    /// The client started over.
    pub fn forget(&mut self) {
        *self = Sidebar::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: &str = "soulboard";

    /// Whether the board comes back, after one update to spare.
    fn comes_back(sidebar: &mut Sidebar) -> bool {
        let at_once = sidebar.reclaim();
        let next = sidebar.reclaim();
        assert!(!at_once && !sidebar.reclaim());
        next
    }

    #[test]
    fn clearing_and_removing_another_objective_brings_the_board_back() {
        let mut sidebar = Sidebar::default();
        sidebar.shows("kills", OWN);
        assert!(sidebar.taken());
        assert!(!comes_back(&mut sidebar));
        // Cleared by command: the objective is only taken away.
        sidebar.removes("kills");
        assert!(!sidebar.taken());
        assert!(comes_back(&mut sidebar));
        // Removed while shown: a display packet with its old name follows.
        sidebar.shows("kills", OWN);
        assert!(!sidebar.taken());
        assert!(comes_back(&mut sidebar));
        sidebar.adds("kills");
        sidebar.shows("kills", OWN);
        assert!(!comes_back(&mut sidebar));
        sidebar.shows("", OWN);
        assert!(comes_back(&mut sidebar));
    }

    #[test]
    fn a_swapped_objective_keeps_the_sidebar() {
        // remove A, add B, display B: what the server sends when B takes A's place.
        for looks_in_between in [0, 1] {
            let mut sidebar = Sidebar::default();
            sidebar.shows("a", OWN);
            sidebar.removes("a");
            for _ in 0..looks_in_between {
                assert!(!sidebar.reclaim());
            }
            sidebar.adds("b");
            sidebar.shows("b", OWN);
            assert!(!sidebar.reclaim() && !sidebar.reclaim());
            assert!(sidebar.taken());
        }
    }

    #[test]
    fn remembers_what_the_board_covers_while_the_client_has_it() {
        let mut sidebar = Sidebar::default();
        sidebar.shows("game", OWN);
        sidebar.shows(OWN, OWN);
        assert_eq!(sidebar.before(), Some("game"));
        sidebar.removes("health");
        assert_eq!(sidebar.before(), Some("game"));
        sidebar.removes("game");
        assert_eq!(sidebar.before(), None);
        // Cleared on purpose, then covered: nothing to give back.
        sidebar.adds("game");
        sidebar.shows("game", OWN);
        sidebar.shows("", OWN);
        sidebar.shows(OWN, OWN);
        assert_eq!(sidebar.before(), None);
    }

    #[test]
    fn other_objectives_and_the_own_one_leave_it_alone() {
        let mut sidebar = Sidebar::default();
        sidebar.shows("game", OWN);
        sidebar.removes("health");
        assert!(sidebar.taken());
        sidebar.shows(OWN, OWN);
        assert!(!sidebar.taken());
        // Theirs is gone while the board stands there.
        sidebar.removes("game");
        assert!(!comes_back(&mut sidebar));
    }
}
