//! Reads the tables of `conditions.toml`.

use toml::{Table, Value};

use super::{Reader, get, plain, text_of};
use crate::logic::condition::{Condition, Op, Side};

impl Reader {
    fn side(
        &mut self,
        table: &Table,
        at: &str,
        key: &str,
        parse_key: &str,
        parse: bool,
    ) -> Option<Side> {
        let text = get(table, key).and_then(text_of);
        if text.is_none() {
            self.warn(at, &format!("needs {key}"));
        }
        Some(Side {
            text: text?,
            parse: self.flag(table, at, parse_key, parse),
        })
    }

    pub(super) fn condition(&mut self, table: &Table, at: &str) -> Option<Condition> {
        let kind = get(table, "type").and_then(Value::as_str).map(plain);
        let op = match kind.as_deref() {
            Some("permission" | "haspermission") => {
                self.known(table, at, &["type", "permission", "parsepermission"]);
                let node = self.side(table, at, "permission", "parsepermission", false)?;
                return Some(Condition::Permission(node));
            }
            Some("equals") => Op::Equals,
            Some("contains") => Op::Contains,
            Some("startswith") => Op::StartsWith,
            Some("endswith") => Op::EndsWith,
            Some("greaterthan") => Op::Greater,
            Some("lessthan") => Op::Less,
            _ => {
                self.warn(at, "unknown or missing type");
                return None;
            }
        };
        let keys = [
            "type",
            "input",
            "value",
            "parseinput",
            "parsevalue",
            "ignorecase",
            "orequal",
        ];
        self.known(table, at, &keys);
        Some(Condition::Compare {
            op,
            input: self.side(table, at, "input", "parseinput", true)?,
            value: self.side(table, at, "value", "parsevalue", false)?,
            ignore_case: self.flag(table, at, "ignorecase", false),
            or_equal: self.flag(table, at, "orequal", false),
        })
    }
}
