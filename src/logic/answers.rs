//! The last answers of other plugins for one player. Asking them may be slow or never end, so a
//! board shows the last answer while the next is fetched elsewhere, one fetch per name.

use std::collections::{BTreeSet, HashMap};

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
    fetching: BTreeSet<String>,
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

    /// The names to fetch now: the wanted ones without a fetch under way.
    pub fn take(&mut self) -> Vec<String> {
        let wanted = std::mem::take(&mut self.wanted).into_iter();
        wanted
            .filter(|name| self.fetching.insert(name.clone()))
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

    #[test]
    fn keeps_the_last_answer_and_fetches_each_name_once_at_a_time() {
        let mut answers = Answers::default();
        assert!(answers.take().is_empty());
        assert_eq!(answers.ask("money", false), None);
        assert_eq!(answers.take(), ["money"]);
        // Asked again while the fetch runs: no second one, but other names start.
        assert_eq!(answers.ask("money", false), None);
        assert_eq!(answers.ask("rank", false), None);
        assert_eq!(answers.take(), ["rank"]);
        assert!(answers.store("money", Some("$1".into())));
        assert_eq!(answers.ask("money", false), Some(Some("$1".into())));
        assert_eq!(answers.take(), ["money"]);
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
        answers.take();
        answers.failed("money");
        answers.ask("money", false);
        assert_eq!(answers.take(), ["money"]);
    }
}
