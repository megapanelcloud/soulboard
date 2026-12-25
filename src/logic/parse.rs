//! Reads `boards.toml` and `conditions.toml`. A file that is no TOML is an error; a wrong
//! element is left out and reported.

use toml::de::DeTable;
use toml::{Table, Value};

mod conditions;

use super::board::{Board, Book, Entry, Frame, Line, Variant};
use super::condition::{Rule, Rules};
use super::template;

/// Lines of one board in the file; more than a client shows, as rules may hide some.
const MAX_ENTRIES: usize = 64;
const MAX_TICKS: i64 = 72_000;

#[derive(Clone, Copy)]
struct Defaults {
    visible_for: u64,
    render_every: u64,
    hide_number: bool,
}

const DEFAULTS: Defaults = Defaults {
    visible_for: 20,
    render_every: 10,
    hide_number: false,
};

struct Reader {
    /// Names of the conditions, by their index.
    names: Vec<String>,
    warnings: Vec<String>,
}

/// `hide-numbers`, `hide_numbers` and `hideNumbers` are the same key.
fn plain(key: &str) -> String {
    key.chars()
        .filter(|c| *c != '-' && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

fn get<'a>(table: &'a Table, key: &str) -> Option<&'a Value> {
    table.iter().find(|(k, _)| plain(k) == key).map(|(_, v)| v)
}

fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Integer(n) => Some(n.to_string()),
        Value::Float(n) => Some(n.to_string()),
        Value::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

fn read_toml(file: &str, text: &str) -> Result<Table, String> {
    text.parse::<Table>().map_err(|e| {
        let line = e.span().map_or(0, |span| {
            text.get(..span.start)
                .map_or(0, |head| head.matches('\n').count() + 1)
        });
        format!("{file}, line {line}: {}", e.message())
    })
}

/// The keys of a file's top tables in the order they are written; a `Table` sorts them.
fn written_order(text: &str) -> Vec<String> {
    let Ok(table) = DeTable::parse(text) else {
        return Vec::new();
    };
    let mut keys: Vec<_> = table.get_ref().keys().collect();
    keys.sort_by_key(|key| key.span().start);
    keys.iter().map(|key| key.get_ref().to_string()).collect()
}

impl Reader {
    fn warn(&mut self, at: &str, what: &str) {
        self.warnings.push(format!("{at}: {what}"));
    }

    fn known(&mut self, table: &Table, at: &str, keys: &[&str]) {
        for key in table.keys() {
            if !keys.contains(&plain(key).as_str()) {
                self.warn(at, &format!("unknown key {key}"));
            }
        }
    }

    fn flag(&mut self, table: &Table, at: &str, key: &str, default: bool) -> bool {
        match get(table, key) {
            None => default,
            Some(Value::Boolean(b)) => *b,
            Some(_) => {
                self.warn(at, &format!("{key} must be true or false"));
                default
            }
        }
    }

    fn ticks(&mut self, table: &Table, at: &str, key: &str, default: u64) -> u64 {
        let Some(value) = get(table, key) else {
            return default;
        };
        let ticks = value.as_integer().filter(|n| (1..=MAX_TICKS).contains(n));
        ticks
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or_else(|| {
                self.warn(at, &format!("{key} must be 1 to {MAX_TICKS} ticks"));
                default
            })
    }

    fn rules(&mut self, table: &Table, at: &str) -> Rules {
        let names: Vec<&Value> = match get(table, "conditions") {
            None => Vec::new(),
            Some(Value::Array(list)) => list.iter().collect(),
            Some(value) => vec![value],
        };
        let rules = names.iter().map(|value| {
            let written = value.as_str().unwrap_or_default();
            let (negated, name) = written
                .strip_prefix('!')
                .map_or((false, written), |name| (true, name));
            let condition = self.names.iter().position(|n| n == name);
            if condition.is_none() {
                let what = format!("unknown condition {value}; this part is never shown");
                self.warn(at, &what);
            }
            Rule { condition, negated }
        });
        Rules(rules.collect())
    }

    fn frame(&mut self, value: &Value, at: &str, defaults: Defaults) -> Option<Frame> {
        let frame = |text: &str, visible_for, render_every| Frame {
            text: text.to_owned(),
            visible_for,
            render_every,
        };
        match value {
            Value::String(text) => Some(frame(text, defaults.visible_for, defaults.render_every)),
            Value::Table(table) => {
                self.known(table, at, &["text", "visiblefor", "renderevery"]);
                let Some(text) = get(table, "text").and_then(Value::as_str) else {
                    self.warn(at, "a frame needs a text");
                    return None;
                };
                let visible = self.ticks(table, at, "visiblefor", defaults.visible_for);
                let every = self.ticks(table, at, "renderevery", defaults.render_every);
                Some(frame(text, visible, every))
            }
            _ => {
                self.warn(at, "a frame is a text or a table with a text");
                None
            }
        }
    }

    fn animation(&mut self, frames: &[Value], at: &str, defaults: Defaults) -> Option<Line> {
        let frames: Vec<Frame> = frames
            .iter()
            .filter_map(|f| self.frame(f, at, defaults))
            .collect();
        if frames.is_empty() {
            self.warn(at, "no frames");
            return None;
        }
        Some(Line { frames })
    }

    /// `text = ".."` or `frames = ..` of a table.
    fn line(&mut self, table: &Table, at: &str, defaults: Defaults) -> Option<Line> {
        let defaults = Defaults {
            visible_for: self.ticks(table, at, "visiblefor", defaults.visible_for),
            render_every: self.ticks(table, at, "renderevery", defaults.render_every),
            ..defaults
        };
        match (get(table, "text"), get(table, "frames")) {
            (Some(text @ Value::String(_)), None) => {
                self.animation(std::slice::from_ref(text), at, defaults)
            }
            (None, Some(Value::Array(frames))) => self.animation(frames, at, defaults),
            (None, Some(frame @ Value::String(_))) => {
                self.animation(std::slice::from_ref(frame), at, defaults)
            }
            _ => {
                self.warn(at, "needs either a text or a list of frames");
                None
            }
        }
    }

    fn variant(&mut self, value: &Value, at: &str, defaults: Defaults) -> Option<Variant> {
        match value {
            Value::Table(table) => {
                let keys = ["text", "frames", "visiblefor", "renderevery", "conditions"];
                self.known(table, at, &keys);
                let rules = self.rules(table, at);
                let line = self.line(table, at, defaults)?;
                Some(Variant { rules, line })
            }
            value => {
                let line = self.animation(std::slice::from_ref(value), at, defaults)?;
                Some(Variant {
                    rules: Rules::default(),
                    line,
                })
            }
        }
    }

    /// A text, a list of texts (an animation), a table, or a list with tables (the first that
    /// holds).
    fn variants(&mut self, value: &Value, at: &str, defaults: Defaults) -> Vec<Variant> {
        match value {
            Value::Array(list) if list.iter().all(Value::is_str) => {
                let line = self.animation(list, at, defaults);
                line.map(|line| Variant {
                    rules: Rules::default(),
                    line,
                })
                .into_iter()
                .collect()
            }
            Value::Array(list) => list
                .iter()
                .filter_map(|v| self.variant(v, at, defaults))
                .collect(),
            value => self.variant(value, at, defaults).into_iter().collect(),
        }
    }

    fn entry(&mut self, value: &Value, at: &str, defaults: Defaults) -> Option<Entry> {
        let mut entry = Entry {
            rules: Rules::default(),
            variants: Vec::new(),
            score: None,
            hide_number: defaults.hide_number,
        };
        let Value::Table(table) = value else {
            entry.variants = self.variants(value, at, defaults);
            return (!entry.variants.is_empty()).then_some(entry);
        };
        let keys = [
            "text",
            "frames",
            "first",
            "visiblefor",
            "renderevery",
            "conditions",
            "score",
            "hidenumber",
        ];
        self.known(table, at, &keys);
        entry.rules = self.rules(table, at);
        entry.hide_number = self.flag(table, at, "hidenumber", defaults.hide_number);
        entry.score = self.score(table, at);
        if let Some(first) = get(table, "first") {
            entry.variants = self.variants(first, at, defaults);
        } else if let Some(line) = self.line(table, at, defaults) {
            let rules = Rules::default();
            entry.variants = vec![Variant { rules, line }];
        }
        (!entry.variants.is_empty()).then_some(entry)
    }

    fn score(&mut self, table: &Table, at: &str) -> Option<String> {
        let value = get(table, "score")?;
        let text = text_of(value);
        let usable = |t: &String| template::has_placeholder(t) || t.trim().parse::<f64>().is_ok();
        if !text.as_ref().is_some_and(usable) {
            let what = format!("score {value} is no number; the line is left out");
            self.warn(at, &what);
            // Kept as written, so the line does not show with another number.
            return Some(value.to_string());
        }
        text
    }

    fn board(&mut self, name: &str, table: &Table) -> Board {
        let at = format!("boards.toml, {name}");
        let keys = [
            "title",
            "lines",
            "conditions",
            "hidenumbers",
            "visiblefor",
            "renderevery",
        ];
        self.known(table, &at, &keys);
        let defaults = Defaults {
            visible_for: self.ticks(table, &at, "visiblefor", DEFAULTS.visible_for),
            render_every: self.ticks(table, &at, "renderevery", DEFAULTS.render_every),
            hide_number: self.flag(table, &at, "hidenumbers", DEFAULTS.hide_number),
        };
        let title = match get(table, "title") {
            Some(value) => self.variants(value, &format!("{at}, title"), defaults),
            None => {
                self.warn(&at, "no title");
                Vec::new()
            }
        };
        let lines = get(table, "lines").and_then(Value::as_array);
        if lines.is_none() {
            self.warn(&at, "no list of lines");
        }
        let lines = lines.map(Vec::as_slice).unwrap_or_default();
        if lines.len() > MAX_ENTRIES {
            self.warn(&at, &format!("only the first {MAX_ENTRIES} lines are used"));
        }
        let entries = lines
            .iter()
            .take(MAX_ENTRIES)
            .enumerate()
            .filter_map(|(i, v)| self.entry(v, &format!("{at}, line {}", i + 1), defaults))
            .collect();
        Board {
            name: name.to_owned(),
            rules: self.rules(table, &at),
            title,
            entries,
        }
    }
}

/// The boards and conditions, and what was wrong in them.
pub fn book(boards: &str, conditions: &str) -> Result<(Book, Vec<String>), String> {
    let conditions = read_toml("conditions.toml", conditions)?;
    let order = written_order(boards);
    let boards = read_toml("boards.toml", boards)?;
    let mut reader = Reader {
        names: Vec::new(),
        warnings: Vec::new(),
    };
    let mut book = Book::default();
    for (name, value) in &conditions {
        let at = format!("conditions.toml, {name}");
        let condition = value.as_table().and_then(|t| reader.condition(t, &at));
        if let Some(condition) = condition {
            reader.names.push(name.clone());
            book.conditions.push(condition);
        } else if !value.is_table() {
            reader.warn(&at, "is no table");
        }
    }
    for (name, value) in order.iter().filter_map(|name| boards.get_key_value(name)) {
        let fine = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
        match value.as_table() {
            Some(_) if !name.chars().all(fine) || name.eq_ignore_ascii_case("none") => {
                let what = "a board's name is letters, digits, - and _, and not \"none\"";
                reader.warn(&format!("boards.toml, {name}"), what);
            }
            Some(_) if book.find(name).is_some() => {
                let what = "never used: another board has this name in other letter case";
                reader.warn(&format!("boards.toml, {name}"), what);
            }
            Some(table) => {
                let board = reader.board(name, table);
                book.boards.push(board);
            }
            None => reader.warn(&format!("boards.toml, {name}"), "is no table"),
        }
    }
    Ok((book, reader.warnings))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONDITIONS: &str = r#"
[low]
type = "LessThan"
input = "%player_health%"
value = 10
[staff]
type = "permission"
permission = "my.staff"
"#;

    #[test]
    fn reads_every_way_to_write_a_line() {
        let boards = r#"
[main]
title = ["a", "b"]
hideNumbers = true
render-every = 40
lines = [
  "",
  "text",
  ["x", "y"],
  { text = "t", score = 3, hide-number = false, conditions = "!low" },
  { first = [ { conditions = ["low"], frames = [ { text = "f", visibleFor = 5 } ] }, "other" ] },
]
"#;
        let (book, warnings) = book(boards, CONDITIONS).unwrap();
        assert_eq!(warnings, Vec::<String>::new());
        let board = book.find("MAIN").unwrap();
        assert_eq!(board.title.len(), 1);
        assert_eq!(board.title[0].line.frames.len(), 2);
        let entries = &board.entries;
        assert_eq!(entries.len(), 5);
        assert_eq!(entries[0].variants[0].line.frames[0].text, "");
        assert!(entries[1].hide_number);
        assert_eq!(entries[1].variants[0].line.frames[0].render_every, 40);
        assert_eq!(entries[2].variants[0].line.frames.len(), 2);
        assert_eq!(entries[3].score.as_deref(), Some("3"));
        assert!(!entries[3].hide_number);
        assert!(entries[3].rules.0[0].negated);
        assert_eq!(entries[4].variants.len(), 2);
        assert_eq!(entries[4].variants[0].line.frames[0].visible_for, 5);
    }

    #[test]
    fn reports_mistakes_and_keeps_the_rest() {
        let boards = r#"
[main]
title = "t"
colour = 1
lines = [ { frame = "x" }, { text = "ok", conditions = ["nope"], visible-for = 0 } ]
["bad name"]
title = "t"
"#;
        let (book, warnings) = book(boards, "[x]\ntype = \"what\"").unwrap();
        assert_eq!(book.boards.len(), 1);
        assert_eq!(book.boards[0].entries.len(), 1);
        assert_eq!(book.boards[0].entries[0].rules.0[0].condition, None);
        for part in [
            "unknown or missing type",
            "unknown key colour",
            "unknown key frame",
        ] {
            assert!(warnings.iter().any(|w| w.contains(part)), "{part}");
        }
        assert!(warnings.iter().any(|w| w.contains("never shown")));
        assert!(warnings.iter().any(|w| w.contains("visiblefor must be")));
        assert!(warnings.iter().any(|w| w.contains("bad name")));
    }

    #[test]
    fn a_broken_file_names_its_line() {
        let error = book("[main]\ntitle = ", "").unwrap_err();
        assert!(error.starts_with("boards.toml, line 2:"), "{error}");
    }

    #[test]
    fn hidden_boards_and_scores_that_are_no_number_are_reported() {
        let (book, warnings) = book(
            "[default]\ntitle='a'\nlines=[]\n[Default]\ntitle='b'\nlines=[]\n\
             [s]\ntitle='s'\nlines=[{ text = 'x', score = 'abc' }, { text = 'y', score = '%v%' }, \
             { text = 'z', score = 7 }]\n",
            "",
        )
        .unwrap();
        assert_eq!(book.boards.len(), 2);
        // Of two names that differ in case only, the one written first counts.
        assert_eq!(book.boards[0].name, "default");
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(
            warnings[0].starts_with("boards.toml, Default:"),
            "{warnings:?}"
        );
        assert!(warnings[1].contains("no number"), "{warnings:?}");
    }
}
