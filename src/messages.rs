//! Chat messages of `lang/`, in each player's language; the console reads English.

use soulshale_plugin::prelude::*;
use soulshale_plugin::{TextColor, raw, translations};

use crate::config::Style;

/// Who ran a command.
#[derive(Clone, Copy, Debug)]
pub enum Actor {
    Console,
    Player(Uuid),
}

/// A value in a message: a word, or a text of `lang/` named by its key.
#[derive(Clone, Copy)]
pub enum Arg<'a> {
    Word(&'a str),
    Key(&'a str),
}

pub fn color(name: &str) -> TextColor {
    TextColor::parse(name).unwrap_or(TextColor::GRAY)
}

/// The English text of a key, for the console.
pub fn english(key: &str) -> String {
    translations::pattern(key, "en_us").unwrap_or_else(|_| key.to_owned())
}

pub fn fill(pattern: &str, args: &[String]) -> String {
    let mut args = args.iter();
    let mut parts = pattern.split("%s");
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        text.push_str(args.next().map_or("", String::as_str));
        text.push_str(part);
    }
    text
}

/// A chat line that starts with the plugin's prefix.
pub fn prefixed(style: &Style, line: Component) -> Component {
    let mut whole = Component::empty();
    if !style.prefix.is_empty() {
        whole = whole
            .append(Component::text(style.prefix.clone()).color(color(&style.accent)))
            .append(Component::text(" \u{203a} ").color(TextColor::DARK_GRAY));
    }
    whole.append(line)
}

/// A translated line with its values picked out.
pub fn line(style: &Style, key: &str, args: &[Arg<'_>], base: &str) -> Component {
    let value = color(&style.value);
    let args = args.iter().map(|arg| match arg {
        Arg::Word(word) => Component::text(*word).color(value),
        Arg::Key(key) => Component::translatable(*key).color(value),
    });
    Component::translatable(key).args(args).color(color(base))
}

/// Sends a prefixed message; the player may have left meanwhile.
pub fn tell(style: &Style, actor: Actor, key: &str, args: &[Arg<'_>]) {
    send(style, actor, key, args, &style.text);
}

pub fn fail(style: &Style, actor: Actor, key: &str, args: &[Arg<'_>]) {
    send(style, actor, key, args, &style.error);
}

fn send(style: &Style, actor: Actor, key: &str, args: &[Arg<'_>], base: &str) {
    match actor {
        Actor::Console => {
            let args: Vec<String> = args
                .iter()
                .map(|arg| match arg {
                    Arg::Word(word) => (*word).to_owned(),
                    Arg::Key(key) => english(key),
                })
                .collect();
            soulshale_plugin::info!("{}", fill(&english(key), &args));
        }
        Actor::Player(id) => {
            let message = prefixed(style, line(style, key, args, base));
            let _ = raw::players::send_message(id, &message.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_the_gaps_in_order() {
        let args = ["a".to_owned(), "b".to_owned()];
        assert_eq!(fill("%s sees %s.", &args), "a sees b.");
        assert_eq!(fill("%s and %s", &args[..1]), "a and ");
    }

    #[test]
    fn every_language_has_every_text() {
        let keys = |json| {
            let map: std::collections::BTreeMap<String, String> =
                serde_json::from_str(json).unwrap();
            map.into_iter()
                .map(|(key, text)| (key, text.matches("%s").count()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            keys(include_str!("../lang/en_us.json")),
            keys(include_str!("../lang/de_de.json"))
        );
    }
}
