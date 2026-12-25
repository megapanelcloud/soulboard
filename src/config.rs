//! `config.toml`: how often boards are updated, which world has which, and the chat colours.

use serde::Deserialize;
use soulshale_plugin::TextColor;
use toml::{Table, Value};

use crate::logic::worlds::WorldBoards;

pub const DEFAULTS: &str = include_str!("../config.toml");
pub const BOARDS: &str = include_str!("../boards.toml");
pub const CONDITIONS: &str = include_str!("../conditions.toml");

const VERSION: u32 = 1;
const KEYS: [&str; 5] = [
    "config-version",
    "update-ticks",
    "check-ticks",
    "worlds",
    "style",
];
const WORLD_KEYS: [&str; 2] = ["match", "boards"];
const STYLE_KEYS: [&str; 5] = ["prefix", "accent", "text", "value", "error"];

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Style {
    /// Put before chat messages; empty for none.
    pub prefix: String,
    pub accent: String,
    pub text: String,
    pub value: String,
    pub error: String,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            prefix: "SoulBoard".to_owned(),
            accent: "#5ec8ff".to_owned(),
            text: "gray".to_owned(),
            value: "white".to_owned(),
            error: "red".to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    pub config_version: u32,
    pub update_ticks: u64,
    pub check_ticks: u64,
    pub worlds: Vec<WorldBoards>,
    pub style: Style,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            config_version: VERSION,
            update_ticks: 2,
            check_ticks: 10,
            worlds: vec![WorldBoards {
                pattern: "*".to_owned(),
                boards: vec!["default".to_owned()],
            }],
            style: Style::default(),
        }
    }
}

/// Keys nothing reads, which are typos more often than not.
fn unknown_keys(file: &Table) -> Vec<String> {
    let mut found = Vec::new();
    let mut look = |at: &str, table: &Table, known: &[&str]| {
        for key in table.keys().filter(|key| !known.contains(&key.as_str())) {
            found.push(format!("config.toml: unknown key {at}{key}"));
        }
    };
    look("", file, &KEYS);
    if let Some(Value::Table(style)) = file.get("style") {
        look("style.", style, &STYLE_KEYS);
    }
    let worlds = file.get("worlds").and_then(Value::as_array);
    for world in worlds.into_iter().flatten().filter_map(Value::as_table) {
        look("worlds.", world, &WORLD_KEYS);
    }
    found
}

fn unknown_colors(style: &Style) -> Vec<String> {
    let colors = [
        ("accent", &style.accent),
        ("text", &style.text),
        ("value", &style.value),
        ("error", &style.error),
    ];
    let unknown = colors
        .iter()
        .filter(|(_, color)| TextColor::parse(color).is_none());
    unknown
        .map(|(key, color)| {
            format!("config.toml: style.{key} \"{color}\" is no colour; gray is used")
        })
        .collect()
}

impl Settings {
    /// The settings, with out-of-range numbers moved into range and reported.
    pub fn parse(text: &str) -> Result<(Settings, Vec<String>), String> {
        let mut settings: Settings = toml::from_str(text).map_err(|e| {
            let line = e.span().map_or(0, |span| {
                text.get(..span.start)
                    .map_or(0, |head| head.matches('\n').count() + 1)
            });
            format!("config.toml, line {line}: {}", e.message())
        })?;
        let mut warnings = text
            .parse::<Table>()
            .map(|file| unknown_keys(&file))
            .unwrap_or_default();
        warnings.extend(unknown_colors(&settings.style));
        if settings.config_version != VERSION {
            let found = settings.config_version;
            warnings.push(format!("config.toml: config-version {found} is unknown"));
        }
        let mut clamp = |name: &str, value: &mut u64, most: u64| {
            let inside = (*value).clamp(1, most);
            if inside != *value {
                warnings.push(format!("config.toml: {name} must be 1 to {most}"));
                *value = inside;
            }
        };
        clamp("update-ticks", &mut settings.update_ticks, 100);
        clamp("check-ticks", &mut settings.check_ticks, 1200);
        Ok((settings, warnings))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::parse;

    #[test]
    fn the_shipped_files_are_clean_and_complete() {
        let (settings, warnings) = Settings::parse(DEFAULTS).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(settings.style, Style::default());
        let (book, warnings) = parse::book(BOARDS, CONDITIONS).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        for world in &settings.worlds {
            for name in &world.boards {
                assert!(book.find(name).is_some(), "{name}");
            }
        }
        for board in &book.boards {
            assert!(board.entries.len() <= 15, "{}", board.name);
            assert!(!board.title.is_empty());
        }
    }

    #[test]
    fn unknown_keys_and_colours_are_reported() {
        let text = "update-tick = 5\n[style]\naccent = 'bleu'\ntxt = 'red'\nvalue = '#ff0000'\n\
                    [[worlds]]\nmatch = '*'\nboards = []\nboard = 'x'\n";
        let (_, warnings) = Settings::parse(text).unwrap();
        assert_eq!(
            warnings,
            [
                "config.toml: unknown key update-tick",
                "config.toml: unknown key style.txt",
                "config.toml: unknown key worlds.board",
                "config.toml: style.accent \"bleu\" is no colour; gray is used",
            ]
        );
    }

    #[test]
    fn wrong_values_are_reported() {
        let (settings, warnings) = Settings::parse("update-ticks = 0\ncheck-ticks = 9999").unwrap();
        assert_eq!((settings.update_ticks, settings.check_ticks), (1, 1200));
        assert_eq!(warnings.len(), 2);
        let error = Settings::parse("\nupdate-ticks = 'x'").unwrap_err();
        assert!(error.starts_with("config.toml, line 2:"), "{error}");
    }
}
