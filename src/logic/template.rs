//! Placeholders (`%name%`) and formatting codes in configured texts.

/// Where the values of placeholders and permissions come from.
pub trait Source {
    /// The value of a placeholder named without its percent signs; `None` when nothing knows it.
    fn value(&mut self, name: &str) -> Option<String>;
    fn permitted(&mut self, node: &str) -> bool;
    /// Whether the value of `name` is still being fetched, so it is not known to be unknown.
    fn pending(&self, _name: &str) -> bool {
        false
    }
}

/// A piece of a text: literal, or the name of a placeholder.
#[derive(Debug, PartialEq, Eq)]
enum Piece<'a> {
    Text(&'a str),
    Name(&'a str),
}

fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.:-".contains(c))
}

/// Splits a text at its placeholders. A `%` that opens no placeholder stays as written, so
/// `50% off` needs no escape.
fn pieces(mut text: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(open) = text.get(from..).and_then(|t| t.find('%')).map(|i| i + from) {
        let (before, rest) = text.split_at(open);
        let after = rest.get(1..).unwrap_or_default();
        match after.split_once('%') {
            Some((name, tail)) if is_name(name) => {
                if !before.is_empty() {
                    out.push(Piece::Text(before));
                }
                out.push(Piece::Name(name));
                text = tail;
                from = 0;
            }
            _ => from = open + 1,
        }
    }
    if !text.is_empty() {
        out.push(Piece::Text(text));
    }
    out
}

/// For conditions: values as they are, unknown placeholders left in place.
pub fn substitute_raw(template: &str, source: &mut dyn Source) -> String {
    let mut out = String::new();
    for piece in pieces(template) {
        match piece {
            Piece::Text(text) => out.push_str(text),
            Piece::Name(name) => match source.value(name) {
                Some(value) => out.push_str(&value),
                None => out.extend(["%", name, "%"]),
            },
        }
    }
    out
}

/// Characters of another plugin's value that reach a board.
pub const LONGEST: usize = 256;

/// Cuts a long value of another plugin and ends it with `…`, never inside a colour code.
pub fn shorten(mut value: String) -> String {
    let Some((end, _)) = value.char_indices().nth(LONGEST) else {
        return value;
    };
    value.truncate(end);
    if let Some(start) = broken_code(&value) {
        value.truncate(start);
    }
    value.push('…');
    value
}

/// Where a colour code begins that the end of the text cuts off.
fn broken_code(text: &str) -> Option<usize> {
    // The longest code, `&x&r&r&g&g&b&b`, has 14 characters.
    let tail: Vec<(usize, char)> = text.char_indices().rev().take(13).collect();
    tail.iter().rev().enumerate().find_map(|(i, (at, c))| {
        let rest: Vec<char> = tail.iter().rev().skip(i + 1).map(|(_, c)| *c).collect();
        let cut = matches!(c, '&' | '§')
            && match rest.first() {
                None => true,
                Some('#') => rest.len() < 7 && rest.iter().skip(1).all(char::is_ascii_hexdigit),
                // Whole, it takes 13 characters after the first, more than the tail holds.
                Some('x' | 'X') => rest.iter().skip(1).enumerate().all(|(n, c)| {
                    if n % 2 == 0 {
                        matches!(c, '&' | '§')
                    } else {
                        c.is_ascii_hexdigit()
                    }
                }),
                Some(_) => false,
            };
        cut.then_some(*at)
    })
}

/// Stands after every value until the codes are translated, so that a value ending in `&` does
/// not make a code with the text behind it.
const END_OF_VALUE: char = '\0';

/// A value may carry colour codes, but no markup: a player's name must not add click actions.
/// Backslashes first, or one in the value would take the escape away from a `<`.
fn escape(value: &str) -> String {
    value
        .replace(END_OF_VALUE, "")
        .replace('\\', "\\\\")
        .replace('<', "\\<")
}

pub fn has_placeholder(text: &str) -> bool {
    pieces(text).iter().any(|p| matches!(p, Piece::Name(_)))
}

/// A configured text with its placeholders filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filled {
    /// Markup, with unknown placeholders left out.
    pub text: String,
    pub missing: Vec<String>,
    /// A value is still being fetched, and left out until it is there.
    pub pending: bool,
}

pub fn fill(template: &str, source: &mut dyn Source) -> Filled {
    let mut text = String::new();
    let mut missing = Vec::new();
    let mut pending = false;
    for piece in pieces(template) {
        match piece {
            Piece::Text(literal) => text.push_str(literal),
            Piece::Name(name) => match source.value(name) {
                Some(value) => {
                    text.push_str(&escape(&value));
                    text.push(END_OF_VALUE);
                }
                None if source.pending(name) => pending = true,
                None => missing.push(name.to_owned()),
            },
        }
    }
    Filled {
        text: markup(&text),
        missing,
        pending,
    }
}

const COLORS: [&str; 16] = [
    "black",
    "dark_blue",
    "dark_green",
    "dark_aqua",
    "dark_red",
    "dark_purple",
    "gold",
    "gray",
    "dark_gray",
    "blue",
    "green",
    "aqua",
    "red",
    "light_purple",
    "yellow",
    "white",
];

fn decoration(code: char) -> Option<&'static str> {
    match code {
        'k' => Some("obf"),
        'l' => Some("b"),
        'm' => Some("st"),
        'n' => Some("u"),
        'o' => Some("i"),
        _ => None,
    }
}

/// `#rrggbb` or `x&r&r&g&g&b&b` after a code character: the colour and the characters it takes.
fn hex(rest: &[char]) -> Option<(String, usize)> {
    let (digits, taken): (String, usize) = match rest.first()? {
        '#' => (rest.get(1..7)?.iter().collect(), 7),
        'x' | 'X' => {
            let pairs = rest.get(1..13)?;
            let coded = pairs.iter().step_by(2).all(|c| matches!(c, '&' | '§'));
            coded.then(|| (pairs.iter().skip(1).step_by(2).collect(), 13))?
        }
        _ => return None,
    };
    digits
        .chars()
        .all(|c| c.is_ascii_hexdigit())
        .then_some((digits, taken))
}

/// Turns `&a`, `§l` and `&#ff8800` into `MiniMessage` tags, which stay as they are. As in the
/// game, a colour code ends bold and the other decorations set by codes.
pub fn markup(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut open: Vec<&str> = Vec::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let code = (c == '&' || c == '§')
            .then(|| chars.get(i + 1))
            .flatten()
            .map(char::to_ascii_lowercase);
        let color = code.and_then(|code| {
            let named = code.to_digit(16).and_then(|n| COLORS.get(n as usize));
            named.map(|name| ((*name).to_owned(), 1)).or_else(|| {
                let rest = chars.get(i + 1..)?;
                hex(rest).map(|(digits, taken)| (format!("#{digits}"), taken))
            })
        });
        if let Some((color, taken)) = color {
            for tag in open.drain(..).rev() {
                out.extend(["</", tag, ">"]);
            }
            out.extend(["<", &color, ">"]);
            i += 1 + taken;
        } else if let Some(tag) = code.and_then(decoration) {
            out.extend(["<", tag, ">"]);
            open.push(tag);
            i += 2;
        } else if code == Some('r') {
            open.clear();
            out.push_str("<reset>");
            i += 2;
        } else {
            if c != END_OF_VALUE {
                out.push(c);
            }
            i += 1;
        }
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Fixed values and permissions for tests.
    #[derive(Default)]
    pub struct Fixed {
        pub values: Vec<(String, String)>,
        pub permissions: Vec<String>,
    }

    impl Fixed {
        pub fn new(values: &[(&str, &str)]) -> Fixed {
            Fixed {
                values: values
                    .iter()
                    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                    .collect(),
                permissions: Vec::new(),
            }
        }

        pub fn set(&mut self, name: &str, value: &str) {
            self.values.retain(|(k, _)| k != name);
            self.values.push((name.into(), value.into()));
        }
    }

    impl Source for Fixed {
        fn value(&mut self, name: &str) -> Option<String> {
            let found = self.values.iter().find(|(k, _)| k == name);
            found.map(|(_, v)| v.clone())
        }

        fn permitted(&mut self, node: &str) -> bool {
            self.permissions.iter().any(|p| p == node)
        }
    }

    #[test]
    fn finds_placeholders_and_leaves_percent_signs() {
        use Piece::{Name, Text};
        assert_eq!(pieces("a %x_y% b"), [Text("a "), Name("x_y"), Text(" b")]);
        assert_eq!(pieces("50% off, 20% more"), [Text("50% off, 20% more")]);
        assert_eq!(pieces("100% %name%"), [Text("100% "), Name("name")]);
        assert_eq!(pieces("%a%%b%"), [Name("a"), Name("b")]);
        assert_eq!(pieces("%"), [Text("%")]);
    }

    #[test]
    fn a_value_cannot_undo_the_escape_or_eat_the_next_letter() {
        let mut source = Fixed::new(&[("a", "\\<red>x\\"), ("b", "hi&"), ("c", "&ayes&#ff")]);
        assert_eq!(fill("%a%", &mut source).text, "\\\\\\<red>x\\\\");
        assert_eq!(fill("%b%cash", &mut source).text, "hi&cash");
        assert_eq!(fill("%c%0000", &mut source).text, "<green>yes&#ff0000");
    }

    #[test]
    fn long_values_are_cut_between_codes() {
        let full = "a".repeat(LONGEST);
        assert_eq!(shorten(full.clone()), full);
        assert_eq!(shorten(format!("{full}b")), format!("{full}…"));
        let cut = |code: &str, kept: usize| {
            let head = "a".repeat(LONGEST - kept);
            shorten(format!("{head}{code}tail"))
        };
        for (code, kept) in [("&c", 1), ("&#ff8800", 5), ("§x§f§f§8§8§0§0", 9)] {
            let head = "a".repeat(LONGEST - kept);
            assert_eq!(cut(code, kept), format!("{head}…"), "{code}");
        }
        // Whole codes and escapes stay.
        let head = "a".repeat(LONGEST - 8);
        assert_eq!(cut("&#ff8800", 8), format!("{head}&#ff8800…"));
        let head = "é".repeat(LONGEST - 1);
        assert_eq!(shorten(format!("{head}<<")), format!("{head}<…"));
    }

    #[test]
    fn values_cannot_add_markup_and_unknown_names_are_reported() {
        let mut source = Fixed::new(&[("player_name", "<click:run_command:/op>x\\")]);
        let filled = fill("<gray>%player_name% %nope%", &mut source);
        assert_eq!(filled.text, "<gray>\\<click:run_command:/op>x\\\\ ");
        assert_eq!(filled.missing, ["nope"]);
        assert_eq!(substitute_raw("%nope%", &mut source), "%nope%");
    }

    #[test]
    fn codes_become_tags() {
        assert_eq!(
            markup("&aHi &lyou &cthere"),
            "<green>Hi <b>you </b><red>there"
        );
        assert_eq!(markup("§6&l§oA§rB"), "<gold><b><i>A<reset>B");
        assert_eq!(markup("&#FF8800x"), "<#FF8800>x");
        assert_eq!(markup("§x§f§f§8§8§0§0x"), "<#ff8800>x");
        assert_eq!(markup("Tom & Jerry &"), "Tom & Jerry &");
        assert_eq!(
            markup("<gradient:red:blue>x</gradient>"),
            "<gradient:red:blue>x</gradient>"
        );
        assert_eq!(markup("&#12 &x&1"), "&#12 &x<dark_blue>");
    }
}
