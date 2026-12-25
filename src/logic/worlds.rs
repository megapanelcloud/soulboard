//! Which boards a world has.

use serde::Deserialize;

/// `[[worlds]]` of `config.toml`; the first matching one counts.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct WorldBoards {
    /// A dimension key with `*` for any part, such as `minecraft:the_nether`.
    #[serde(rename = "match")]
    pub pattern: String,
    pub boards: Vec<String>,
}

/// Whether `name` fits `pattern`, ignoring case; `*` stands for any text.
pub fn matches(pattern: &str, name: &str) -> bool {
    let pattern = pattern.to_lowercase();
    let name = name.to_lowercase();
    let mut parts = pattern.split('*');
    let head = parts.next().unwrap_or_default();
    let Some(mut rest) = name.strip_prefix(head) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let Some(tail) = parts.pop() else {
        return rest.is_empty();
    };
    for part in parts {
        match rest.split_once(part) {
            Some((_, after)) => rest = after,
            None => return false,
        }
    }
    rest.ends_with(tail)
}

/// The names of the boards of a world, the preferred first.
pub fn boards_of<'a>(worlds: &'a [WorldBoards], world: &str) -> &'a [String] {
    worlds
        .iter()
        .find(|w| matches(&w.pattern, world))
        .map_or(&[], |w| &w.boards)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_stands_for_any_part() {
        assert!(matches("*", "minecraft:overworld"));
        assert!(matches("minecraft:the_nether", "Minecraft:The_Nether"));
        assert!(!matches("minecraft:the_nether", "minecraft:the_end"));
        assert!(matches("*:pvp_*", "arenas:pvp_one"));
        assert!(matches("a*b*c", "aXbYc"));
        assert!(!matches("a*b*c", "aXc"));
        assert!(!matches("ab*ab", "ab"));
    }

    #[test]
    fn the_first_match_counts() {
        let worlds = [
            WorldBoards {
                pattern: "*nether".into(),
                boards: vec!["nether".into()],
            },
            WorldBoards {
                pattern: "*".into(),
                boards: vec!["default".into()],
            },
        ];
        assert_eq!(boards_of(&worlds, "minecraft:the_nether"), ["nether"]);
        assert_eq!(boards_of(&worlds, "minecraft:overworld"), ["default"]);
        assert!(boards_of(&[], "minecraft:overworld").is_empty());
    }
}
