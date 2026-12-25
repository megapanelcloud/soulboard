//! A scoreboard as `boards.toml` describes it.

use super::condition::{Condition, Rules};

/// Lines a client shows at most.
pub const VISIBLE_LINES: usize = 15;

/// One picture of an animation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub text: String,
    /// Ticks the frame stays.
    pub visible_for: u64,
    /// Ticks after which its placeholders are asked again.
    pub render_every: u64,
}

/// A text that may move: a static one has a single frame, a blank one an empty text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub frames: Vec<Frame>,
}

impl Line {
    /// The index of the frame shown `tick` ticks after the start; `None` without frames.
    pub fn frame_at(&self, tick: u64) -> Option<usize> {
        let total: u64 = self.frames.iter().map(|f| f.visible_for).sum();
        let mut left = tick.checked_rem(total)?;
        self.frames.iter().position(|frame| {
            let here = left < frame.visible_for;
            left = left.saturating_sub(frame.visible_for);
            here
        })
    }
}

/// A line that shows when its rules hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    pub rules: Rules,
    pub line: Line,
}

/// One row of a board: the first of its variants whose rules hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub rules: Rules,
    pub variants: Vec<Variant>,
    /// The number on the right, which also orders the rows; may hold a placeholder.
    pub score: Option<String>,
    pub hide_number: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    pub name: String,
    pub rules: Rules,
    pub title: Vec<Variant>,
    pub entries: Vec<Entry>,
}

/// Everything of `boards.toml` and `conditions.toml`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub conditions: Vec<Condition>,
    pub boards: Vec<Board>,
}

impl Book {
    pub fn find(&self, name: &str) -> Option<&Board> {
        self.boards
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(ticks: &[u64]) -> Line {
        let frames = ticks
            .iter()
            .map(|t| Frame {
                text: t.to_string(),
                visible_for: *t,
                render_every: 20,
            })
            .collect();
        Line { frames }
    }

    #[test]
    fn frames_take_turns_and_start_over() {
        let line = line(&[2, 3]);
        let shown: Vec<_> = (0..7).map(|t| line.frame_at(t).unwrap()).collect();
        assert_eq!(shown, [0, 0, 1, 1, 1, 0, 0]);
        assert_eq!(Line { frames: Vec::new() }.frame_at(3), None);
    }
}
