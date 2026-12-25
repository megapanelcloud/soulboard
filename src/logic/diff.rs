//! The changes between what a client shows and what it should show; only those are sent, so
//! nothing flickers.

use super::view::{Row, Shown};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Change {
    /// A new sidebar with this title.
    Create(String),
    Title(String),
    /// Puts the sidebar back into its place.
    Display,
    Line(Row),
    Remove(usize),
    /// Takes the whole sidebar away.
    Destroy,
}

/// `again` asks to put the sidebar into its place even though it did not change.
pub fn changes(old: Option<&Shown>, new: Option<&Shown>, again: bool) -> Vec<Change> {
    let Some(new) = new else {
        return old.map(|_| Change::Destroy).into_iter().collect();
    };
    let mut out = Vec::new();
    match old {
        None => out.extend([Change::Create(new.title.clone()), Change::Display]),
        Some(old) => {
            if old.title != new.title {
                out.push(Change::Title(new.title.clone()));
            }
            if again {
                out.push(Change::Display);
            }
        }
    }
    let before = old.map(|o| o.rows.as_slice()).unwrap_or_default();
    for row in before {
        if !new.rows.iter().any(|r| r.slot == row.slot) {
            out.push(Change::Remove(row.slot));
        }
    }
    let changed = new.rows.iter().filter(|row| !before.contains(row));
    out.extend(changed.map(|row| Change::Line(row.clone())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(slot: usize, text: &str) -> Row {
        Row {
            slot,
            text: text.into(),
            score: 1,
            number: false,
        }
    }

    fn shown(title: &str, rows: &[Row]) -> Shown {
        Shown {
            title: title.into(),
            rows: rows.to_vec(),
        }
    }

    #[test]
    fn sends_only_what_changed() {
        let old = shown("t", &[row(0, "a"), row(1, "b"), row(2, "c")]);
        let new = shown("t", &[row(0, "a"), row(1, "B"), row(3, "d")]);
        assert_eq!(
            changes(Some(&old), Some(&new), false),
            [
                Change::Remove(2),
                Change::Line(row(1, "B")),
                Change::Line(row(3, "d"))
            ]
        );
        assert!(changes(Some(&old), Some(&old), false).is_empty());
        assert_eq!(changes(Some(&old), Some(&old), true), [Change::Display]);
    }

    #[test]
    fn creates_retitles_and_destroys() {
        let board = shown("t", &[row(0, "a")]);
        assert_eq!(
            changes(None, Some(&board), true),
            [
                Change::Create("t".into()),
                Change::Display,
                Change::Line(row(0, "a"))
            ]
        );
        let renamed = shown("u", &[row(0, "a")]);
        assert_eq!(
            changes(Some(&board), Some(&renamed), false),
            [Change::Title("u".into())]
        );
        assert_eq!(changes(Some(&board), None, false), [Change::Destroy]);
        assert!(changes(None, None, false).is_empty());
    }
}
