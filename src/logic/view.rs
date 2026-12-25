//! What a board shows to one player at a moment: which lines, which frame, filled in.

use super::board::{Board, Book, Entry, VISIBLE_LINES, Variant};
use super::kept::Kept;
use super::template::{self, Source};
use super::worlds::{self, WorldBoards};

/// A line as the client gets it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    /// The entry it comes from, which names it for the client.
    pub slot: usize,
    /// Markup.
    pub text: String,
    /// Orders the rows, highest on top.
    pub score: i32,
    pub number: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub title: String,
    pub rows: Vec<Row>,
}

/// The board a player sees: the forced one when it may be shown, else the first of the world's
/// that may.
pub fn choose<'a>(
    book: &'a Book,
    worlds: &[WorldBoards],
    world: &str,
    forced: Option<&str>,
    source: &mut dyn Source,
) -> Option<&'a Board> {
    let of_world = worlds::boards_of(worlds, world).iter().map(String::as_str);
    forced
        .into_iter()
        .chain(of_world)
        .filter_map(|name| book.find(name))
        .find(|board| board.rules.hold(&book.conditions, source))
}

/// A rendered text, kept until its frame changes or its time is up.
#[derive(Clone, Debug)]
struct Cached {
    variant: usize,
    frame: usize,
    at: u64,
    filled: template::Filled,
}

/// Renders one player's board and remembers what it may keep.
#[derive(Debug, Default)]
pub struct Renderer {
    /// The variant of the title and of every entry that holds, as of the last check.
    title: Option<usize>,
    lines: Vec<Option<usize>>,
    title_cache: Option<Cached>,
    cache: Vec<Option<Cached>>,
    /// The values the texts were filled with.
    values: Kept,
    /// Ticks since the board started.
    tick: u64,
    checked: Option<u64>,
    /// When the first score is to be read again.
    scores_due: Option<u64>,
}

fn holding(book: &Book, variants: &[Variant], source: &mut dyn Source) -> Option<usize> {
    variants
        .iter()
        .position(|v| v.rules.hold(&book.conditions, source))
}

/// Whether a kept text still is the one to show.
fn fresh(cache: Option<&Cached>, variant: usize, frame: usize, tick: u64, every: u64) -> bool {
    cache.is_some_and(|c| {
        let same = c.variant == variant && c.frame == frame;
        same && !c.filled.pending && tick - c.at < every
    })
}

/// Whether a text is at another frame, or too old, than the one kept.
fn stale(variants: &[Variant], chosen: Option<usize>, tick: u64, cache: Option<&Cached>) -> bool {
    let line = chosen.and_then(|v| Some((v, &variants.get(v)?.line)));
    line.is_some_and(|(variant, line)| {
        let frame = line.frame_at(tick);
        let spec = frame.and_then(|f| Some((f, line.frames.get(f)?)));
        spec.is_some_and(|(f, spec)| !fresh(cache, variant, f, tick, spec.render_every))
    })
}

/// The text to show and how long its values may be kept.
fn render<'a>(
    variants: &[Variant],
    chosen: Option<usize>,
    tick: u64,
    cache: &'a mut Option<Cached>,
    values: &mut Kept,
    source: &mut dyn Source,
) -> Option<(&'a template::Filled, u64)> {
    let variant = chosen?;
    let line = &variants.get(variant)?.line;
    let frame = line.frame_at(tick)?;
    let spec = line.frames.get(frame)?;
    if !fresh(cache.as_ref(), variant, frame, tick, spec.render_every) {
        let mut reading = values.reading(source, tick, spec.render_every);
        let filled = template::fill(&spec.text, &mut reading);
        *cache = Some(Cached {
            variant,
            frame,
            at: reading.oldest(),
            filled,
        });
    }
    cache.as_ref().map(|c| (&c.filled, spec.render_every))
}

/// Drops the blank rows that only stood next to a line without a value, so a missing plugin
/// leaves no gap. `None` marks a row left out for that reason.
fn close_gaps(rows: Vec<Option<Row>>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let mut gap = false;
    for row in rows {
        let Some(row) = row else {
            gap = true;
            continue;
        };
        let blank = row.text.is_empty();
        let doubled = blank && out.last().is_none_or(|last| last.text.is_empty());
        if !(gap && doubled) {
            out.push(row);
        }
        gap &= blank;
    }
    if gap && out.last().is_some_and(|r| r.text.is_empty()) {
        out.pop();
    }
    out
}

impl Renderer {
    /// Moves the animations on.
    pub fn advance(&mut self, ticks: u64) {
        self.tick = self.tick.saturating_add(ticks);
    }

    /// Whether [`Renderer::show`] may give another board than last time: a rule, a frame or a
    /// value is due.
    pub fn due(&self, board: &Board, check_every: u64) -> bool {
        self.checked.is_none_or(|at| self.tick - at >= check_every)
            || self.scores_due.is_some_and(|at| self.tick >= at)
            || stale(
                &board.title,
                self.title,
                self.tick,
                self.title_cache.as_ref(),
            )
            || board
                .entries
                .iter()
                .zip(self.lines.iter().zip(&self.cache))
                .any(|(entry, (variant, cache))| {
                    stale(&entry.variants, *variant, self.tick, cache.as_ref())
                })
    }

    /// Asks the rules again when `every` ticks went by, or at once with `now`.
    fn check(
        &mut self,
        book: &Book,
        board: &Board,
        every: u64,
        now: bool,
        source: &mut dyn Source,
    ) {
        let due = self.checked.is_none_or(|at| self.tick - at >= every);
        if !(now || due || self.lines.len() != board.entries.len()) {
            return;
        }
        self.checked = Some(self.tick);
        self.title = holding(book, &board.title, source);
        self.lines = board
            .entries
            .iter()
            .map(|entry| {
                let shown = entry.rules.hold(&book.conditions, source);
                shown.then(|| holding(book, &entry.variants, source))?
            })
            .collect();
        self.cache.resize(board.entries.len(), None);
    }

    fn score(entry: &Entry, fallback: usize, source: &mut dyn Source) -> Option<i32> {
        match &entry.score {
            None => i32::try_from(fallback).ok(),
            Some(text) => {
                let filled = template::substitute_raw(text, source);
                let number = filled.trim().parse::<f64>().ok()?;
                #[allow(clippy::cast_possible_truncation, reason = "a score saturates")]
                number.is_finite().then_some(number.round() as i32)
            }
        }
    }

    /// The board as it looks now, and the placeholders nothing knows.
    pub fn show(
        &mut self,
        book: &Book,
        board: &Board,
        check_every: u64,
        now: bool,
        source: &mut dyn Source,
    ) -> (Shown, Vec<String>) {
        self.check(book, board, check_every, now, source);
        let mut missing = Vec::new();
        let title = render(
            &board.title,
            self.title,
            self.tick,
            &mut self.title_cache,
            &mut self.values,
            source,
        );
        let title = title.map(|(f, _)| {
            missing.extend(f.missing.iter().cloned());
            f.text.clone()
        });
        let mut rows = Vec::new();
        self.scores_due = None;
        let count = board.entries.len();
        let chosen = self.lines.iter().zip(&mut self.cache);
        for (slot, (entry, (variant, cache))) in board.entries.iter().zip(chosen).enumerate() {
            let values = &mut self.values;
            let Some((filled, keep)) =
                render(&entry.variants, *variant, self.tick, cache, values, source)
            else {
                continue;
            };
            if filled.pending || !filled.missing.is_empty() {
                missing.extend(filled.missing.iter().cloned());
                rows.push(None);
                continue;
            }
            let text = filled.text.clone();
            let mut reading = values.reading(source, self.tick, keep);
            let score = Self::score(entry, count - slot, &mut reading);
            if entry.score.is_some() {
                // A score still on its way is asked for again right away.
                let due = reading.oldest() + keep;
                let due = if reading.pending_seen() { 0 } else { due };
                self.scores_due = Some(self.scores_due.map_or(due, |first| first.min(due)));
            }
            if let Some(score) = score {
                rows.push(Some(Row {
                    slot,
                    text,
                    score,
                    number: !entry.hide_number,
                }));
            }
        }
        let mut rows = close_gaps(rows);
        // What the client would cut off; higher scores stay.
        if rows.len() > VISIBLE_LINES {
            rows.sort_by_key(|r| std::cmp::Reverse(r.score));
            rows.truncate(VISIBLE_LINES);
        }
        let title = title.unwrap_or_default();
        (Shown { title, rows }, missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::parse;
    use crate::logic::template::tests::Fixed;

    const CONDITIONS: &str = r#"
[low]
type = "less-than"
input = "%health%"
value = 10
[staff]
type = "permission"
permission = "staff"
"#;

    fn book(boards: &str) -> Book {
        let (book, warnings) = parse::book(boards, CONDITIONS).unwrap();
        assert_eq!(warnings, Vec::<String>::new());
        book
    }

    fn texts(shown: &Shown) -> Vec<&str> {
        shown.rows.iter().map(|r| r.text.as_str()).collect()
    }

    fn worlds(boards: &[&str]) -> Vec<WorldBoards> {
        vec![WorldBoards {
            pattern: "*".into(),
            boards: boards.iter().map(|b| (*b).to_owned()).collect(),
        }]
    }

    #[test]
    fn chooses_by_force_world_and_rules() {
        let book = book(
            "[default]\ntitle='d'\nlines=['a']\n\
             [staff]\ntitle='s'\nlines=['a']\nconditions=['staff']\n\
             [other]\ntitle='o'\nlines=['a']\n",
        );
        let list = worlds(&["missing", "staff", "default"]);
        let mut source = Fixed::new(&[]);
        let name = |forced, source: &mut Fixed| {
            choose(&book, &list, "w", forced, source).map(|b| b.name.clone())
        };
        assert_eq!(name(None, &mut source).as_deref(), Some("default"));
        assert_eq!(name(Some("other"), &mut source).as_deref(), Some("other"));
        assert_eq!(name(Some("staff"), &mut source).as_deref(), Some("default"));
        source.permissions = vec!["staff".into()];
        assert_eq!(name(None, &mut source).as_deref(), Some("staff"));
        assert!(choose(&book, &[], "w", None, &mut source).is_none());
    }

    #[test]
    fn follows_rules_frames_and_refresh_times() {
        let book = book(
            "[b]\ntitle=['x', 'y']\nvisible-for=2\nrender-every=10\nlines=[\
             '%health% hp', { text = 'low!', conditions = ['low'] }, \
             { first = [ { text = 'hurt', conditions = ['low'] }, 'fine' ] } ]\n",
        );
        let board = book.find("b").unwrap();
        let mut source = Fixed::new(&[("health", "20")]);
        let mut renderer = Renderer::default();
        let (shown, _) = renderer.show(&book, board, 10, false, &mut source);
        assert_eq!(shown.title, "x");
        assert_eq!(texts(&shown), ["20 hp", "fine"]);
        assert_eq!(shown.rows[0].score, 3);
        assert_eq!(shown.rows[1].slot, 2);

        source.set("health", "4");
        renderer.advance(2);
        let (shown, _) = renderer.show(&book, board, 10, false, &mut source);
        // The next frame, but neither rules nor values are due.
        assert_eq!(shown.title, "y");
        assert_eq!(texts(&shown), ["20 hp", "fine"]);

        // A static line is one frame: two ticks later it starts over but keeps its value.
        renderer.advance(8);
        let (shown, _) = renderer.show(&book, board, 10, false, &mut source);
        assert_eq!(texts(&shown), ["4 hp", "low!", "hurt"]);
    }

    #[test]
    fn scores_and_frames_keep_values_until_they_are_due() {
        let book = book(
            "[b]\ntitle='t'\nrender-every=10\nvisible-for=2\nlines=[\
             ['a %v%', 'b %v%'], { text = 'x', score = '%v%' } ]\n",
        );
        let board = book.find("b").unwrap();
        let mut source = Fixed::new(&[("v", "1")]);
        let mut renderer = Renderer::default();
        renderer.show(&book, board, 100, false, &mut source);
        source.set("v", "2");
        renderer.advance(2);
        let (shown, _) = renderer.show(&book, board, 100, false, &mut source);
        assert_eq!(texts(&shown), ["b 1", "x"]);
        assert_eq!(shown.rows[1].score, 1);
        renderer.advance(8);
        let (shown, _) = renderer.show(&book, board, 100, false, &mut source);
        assert_eq!(texts(&shown), ["b 2", "x"]);
        assert_eq!(shown.rows[1].score, 2);
    }

    #[test]
    fn an_update_that_is_not_due_would_change_nothing() {
        let book = book(
            "[b]\ntitle=[{ text = 'x', visible-for = 20 }, 'y']\nvisible-for=6\n\
             render-every=14\nlines=[['%v% a', '%v% b'], 'fixed', \
             { text = 'low', conditions = ['low'] }, { text = 's', score = '%health%' }]\n",
        );
        let board = book.find("b").unwrap();
        let mut source = Fixed::new(&[("v", "1"), ("health", "20")]);
        let mut renderer = Renderer::default();
        let mut last = renderer.show(&book, board, 10, false, &mut source).0;
        let mut skipped = 0;
        for step in 1..200_u64 {
            source.set("v", &step.to_string());
            source.set("health", &(step % 17).to_string());
            renderer.advance(2);
            let due = renderer.due(board, 10);
            let shown = renderer.show(&book, board, 10, false, &mut source).0;
            if !due {
                assert_eq!(shown, last, "step {step}");
                skipped += 1;
            }
            last = shown;
        }
        assert!(skipped > 50, "{skipped}");
    }

    #[test]
    fn a_value_still_being_fetched_is_not_missing_and_shows_when_there() {
        struct Fetching(Fixed, bool);
        impl Source for Fetching {
            fn value(&mut self, name: &str) -> Option<String> {
                self.0.value(name).filter(|_| !self.1)
            }
            fn permitted(&mut self, _node: &str) -> bool {
                false
            }
            fn pending(&self, _name: &str) -> bool {
                self.1
            }
        }
        let book = book("[b]\ntitle='t'\nrender-every=100\nlines=['%v%', 'z']\n");
        let board = book.find("b").unwrap();
        let mut source = Fetching(Fixed::new(&[("v", "1")]), true);
        let mut renderer = Renderer::default();
        let (shown, missing) = renderer.show(&book, board, 10, false, &mut source);
        assert_eq!(texts(&shown), ["z"]);
        assert!(missing.is_empty());
        source.1 = false;
        renderer.advance(2);
        let (shown, _) = renderer.show(&book, board, 10, false, &mut source);
        assert_eq!(texts(&shown), ["1", "z"]);
    }

    #[test]
    fn a_line_without_a_value_leaves_no_gap() {
        let book = book(
            "[b]\ntitle='t %nope%'\nlines=['', 'name', '', '%money%', '', 'online', '', '%money%']\n",
        );
        let mut renderer = Renderer::default();
        let board = book.find("b").unwrap();
        let (shown, missing) = renderer.show(&book, board, 10, false, &mut Fixed::new(&[]));
        assert_eq!(shown.title, "t ");
        assert_eq!(texts(&shown), ["", "name", "", "online"]);
        assert_eq!(missing, ["nope", "money", "money"]);
    }

    #[test]
    fn a_gap_inside_a_block_keeps_the_rest() {
        let row = |text: &str| {
            Some(Row {
                slot: 0,
                text: text.into(),
                score: 0,
                number: false,
            })
        };
        let closed = close_gaps(vec![row("a"), None, row("b"), row(""), row(""), row("c")]);
        let texts: Vec<_> = closed.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts, ["a", "b", "", "", "c"]);
    }

    #[test]
    fn scores_come_from_the_file_and_only_fifteen_rows_are_kept() {
        let lines: Vec<String> = (0..20)
            .map(|i| format!("{{ text = 'l{i}', score = {i} }}"))
            .collect();
        let toml = format!(
            "[b]\ntitle='t'\nlines=[{}, {{ text = 'x', score = '%nope%' }}]",
            lines.join(",")
        );
        let book = book(&toml);
        let mut renderer = Renderer::default();
        let board = book.find("b").unwrap();
        let (shown, _) = renderer.show(&book, board, 10, false, &mut Fixed::new(&[]));
        assert_eq!(shown.rows.len(), VISIBLE_LINES);
        assert_eq!(shown.rows[0].text, "l19");
        assert!(shown.rows.iter().all(|r| r.number && r.text != "x"));
    }
}
