//! The last answers of other plugins for one player. Asking them may be slow or never end, so a
//! board shows the last answer while the next is fetched elsewhere, one fetch per name.

use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, Debug)]
struct Fetch {
    /// The threads it went to; they are dropped together.
    round: u64,
    /// Ahead of the refreshes of other players.
    first: bool,
}

#[derive(Debug)]
struct Answer {
    value: Option<String>,
    /// Fetched since the board on screen last changed.
    current: bool,
}

#[derive(Debug, Default)]
pub struct Answers {
    known: HashMap<String, Answer>,
    /// Asked for and not handed to a fetch yet.
    wanted: BTreeSet<String>,
    /// Names with a fetch waiting or under way.
    fetching: HashMap<String, Fetch>,
}

impl Answers {
    /// The last answer for `name`, which is wanted again. `any` also takes one from an earlier
    /// board, as the rules that choose a board do; a text waits for a new one. The outer
    /// `None`: none to use.
    pub fn ask(&mut self, name: &str, any: bool) -> Option<Option<String>> {
        self.wanted.insert(name.to_owned());
        let answer = self.known.get(name).filter(|a| any || a.current);
        answer.map(|a| a.value.clone())
    }

    /// Whether no name was asked for since the last [`Answers::take`].
    pub fn nothing_wanted(&self) -> bool {
        self.wanted.is_empty()
    }

    /// The names to fetch now, each with whether it goes first: the wanted ones without a fetch
    /// under way in this `round` of threads. One the board lacks goes first, also when a refresh
    /// of it is already waiting.
    pub fn take(&mut self, round: u64) -> Vec<(String, bool)> {
        let wanted = std::mem::take(&mut self.wanted).into_iter();
        wanted
            .filter_map(|name| {
                let first = !self.known.get(&name).is_some_and(|a| a.current);
                let under_way = self.fetching.get(&name);
                if under_way.is_some_and(|f| f.round == round && (f.first || !first)) {
                    return None;
                }
                self.fetching.insert(name.clone(), Fetch { round, first });
                Some((name, first))
            })
            .collect()
    }

    /// Keeps an answer; `true` when a board may be waiting for it.
    pub fn store(&mut self, name: &str, value: Option<String>) -> bool {
        self.fetching.remove(name);
        let answer = Answer {
            value,
            current: true,
        };
        let before = self.known.insert(name.to_owned(), answer);
        !before.is_some_and(|a| a.current)
    }

    /// The fetch of `name` could not start; asking again tries again.
    pub fn failed(&mut self, name: &str) {
        self.fetching.remove(name);
    }

    /// The board on screen changes: what is known may be long outdated for the next one.
    pub fn expire(&mut self) {
        for answer in self.known.values_mut() {
            answer.current = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(answers: &mut Answers) -> Vec<String> {
        answers.take(0).into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn keeps_the_last_answer_and_fetches_each_name_once_at_a_time() {
        let mut answers = Answers::default();
        assert!(names(&mut answers).is_empty());
        assert_eq!(answers.ask("money", false), None);
        assert_eq!(names(&mut answers), ["money"]);
        // Asked again while the fetch runs: no second one, but other names start.
        assert_eq!(answers.ask("money", false), None);
        assert_eq!(answers.ask("rank", false), None);
        assert_eq!(names(&mut answers), ["rank"]);
        assert!(answers.store("money", Some("$1".into())));
        assert_eq!(answers.ask("money", false), Some(Some("$1".into())));
        assert_eq!(names(&mut answers), ["money"]);
        assert!(!answers.store("money", Some("$2".into())));
        assert_eq!(answers.ask("money", false), Some(Some("$2".into())));
        // Nothing knows it: an answer too.
        assert!(answers.store("rank", None));
        assert_eq!(answers.ask("rank", false), Some(None));
    }

    #[test]
    fn a_new_board_takes_no_old_answers_but_the_rules_do() {
        let mut answers = Answers::default();
        answers.store("money", Some("$1".into()));
        answers.expire();
        assert_eq!(answers.ask("money", false), None);
        assert_eq!(answers.ask("money", true), Some(Some("$1".into())));
        assert!(answers.store("money", Some("$2".into())));
        assert_eq!(answers.ask("money", false), Some(Some("$2".into())));
    }

    #[test]
    fn a_fetch_that_could_not_start_is_tried_again() {
        let mut answers = Answers::default();
        answers.ask("money", false);
        answers.take(0);
        answers.failed("money");
        answers.ask("money", false);
        assert_eq!(names(&mut answers), ["money"]);
    }

    #[test]
    fn what_the_board_lacks_goes_first() {
        let mut answers = Answers::default();
        answers.ask("rank", false);
        assert_eq!(answers.take(0), [("rank".to_owned(), true)]);
        answers.store("rank", Some("a".into()));
        answers.ask("rank", false);
        assert_eq!(answers.take(0), [("rank".to_owned(), false)]);
        // The board changes while that refresh waits: the same name moves ahead, once.
        answers.expire();
        answers.ask("rank", false);
        assert_eq!(answers.take(0), [("rank".to_owned(), true)]);
        answers.ask("rank", false);
        assert!(answers.take(0).is_empty());
    }

    #[test]
    fn a_fetch_of_dropped_threads_is_asked_again() {
        let mut answers = Answers::default();
        answers.ask("rank", false);
        answers.take(0);
        answers.ask("rank", false);
        assert_eq!(answers.take(1), [("rank".to_owned(), true)]);
    }
}
