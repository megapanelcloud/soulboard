//! The players waiting for one value. Those whose board lacks it go first, in turns with the
//! others, so that neither wait for ever.

use std::collections::VecDeque;

#[derive(Debug)]
pub struct Queue<J> {
    first: VecDeque<(u128, J)>,
    others: VecDeque<(u128, J)>,
    /// The last one served was from `first`.
    took_first: bool,
}

impl<J> Default for Queue<J> {
    fn default() -> Self {
        Queue {
            first: VecDeque::new(),
            others: VecDeque::new(),
            took_first: false,
        }
    }
}

impl<J> Queue<J> {
    /// Adds a player's job in place of one they have waiting.
    pub fn push(&mut self, player: u128, job: J, first: bool) {
        self.first.retain(|(waiting, _)| *waiting != player);
        self.others.retain(|(waiting, _)| *waiting != player);
        let queue = if first {
            &mut self.first
        } else {
            &mut self.others
        };
        queue.push_back((player, job));
    }

    pub fn pop(&mut self) -> Option<J> {
        let turn = !self.took_first || self.others.is_empty();
        self.took_first = turn && !self.first.is_empty();
        let queue = if self.took_first {
            &mut self.first
        } else {
            &mut self.others
        };
        queue.pop_front().map(|(_, job)| job)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(queue: &mut Queue<u128>) -> Vec<u128> {
        std::iter::from_fn(|| queue.pop()).collect()
    }

    #[test]
    fn serves_those_who_lack_the_value_first_in_turns_with_the_others() {
        let mut queue = Queue::default();
        for player in [1, 2, 3] {
            queue.push(player, player, false);
        }
        for player in [7, 8] {
            queue.push(player, player, true);
        }
        assert_eq!(drain(&mut queue), [7, 1, 8, 2, 3]);
    }

    #[test]
    fn keeps_one_job_of_a_player() {
        let mut queue = Queue::default();
        queue.push(1, 1, false);
        queue.push(2, 2, false);
        queue.push(2, 2, true);
        assert_eq!(drain(&mut queue), [2, 1]);
    }
}
