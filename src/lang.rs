//! English texts for the keys a changed `lang/en_us.json` does not have, such as one kept from
//! an earlier version.

use std::collections::BTreeMap;

use soulshale_plugin::prelude::*;
use soulshale_plugin::translations;

const BUNDLED: &str = include_str!("../lang/en_us.json");

fn bundled() -> Result<BTreeMap<String, String>> {
    serde_json::from_str(BUNDLED).map_err(|e| Error::msg(format!("bundled texts: {e}")))
}

fn missing(
    texts: BTreeMap<String, String>,
    known: impl Fn(&str) -> bool,
) -> BTreeMap<String, String> {
    texts.into_iter().filter(|(key, _)| !known(key)).collect()
}

/// Registers only what the installed files lack, as registered texts win over the files.
pub fn fill_missing() -> Result<()> {
    let missing = missing(bundled()?, |key| {
        translations::pattern(key, "en_us").is_ok()
    });
    if missing.is_empty() {
        return Ok(());
    }
    let json = serde_json::to_string(&missing).map_err(|e| Error::msg(e.to_string()))?;
    translations::register("en_us", &json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unknown_keys_are_filled_in() {
        let texts = bundled().unwrap();
        assert!(texts.contains_key("soulboard.shown"));
        let left = missing(texts, |key| key != "soulboard.shown");
        assert_eq!(left.keys().collect::<Vec<_>>(), ["soulboard.shown"]);
    }
}
