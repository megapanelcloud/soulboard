//! The placeholders SoulBoard answers itself; every other one, and money, comes from the last
//! answer fetched in the background.

use std::collections::HashSet;
use std::time::Instant;

use soulshale_plugin::abi::players::PlayerInfo;
use soulshale_plugin::prelude::*;
use soulshale_plugin::{World, raw, server};

use crate::app::{App, lock};
use crate::logic::template::Source;
use crate::session::Link;

const DIMENSIONS: [(&str, &str); 3] = [
    ("minecraft:overworld", "Overworld"),
    ("minecraft:the_nether", "Nether"),
    ("minecraft:the_end", "The End"),
];

/// A world's name for players: `minecraft:sky_islands` is "Sky Islands".
pub fn world_name(dimension: &str) -> String {
    if let Some((_, name)) = DIMENSIONS.iter().find(|(key, _)| *key == dimension) {
        return (*name).to_owned();
    }
    let path = dimension.rsplit([':', '/']).next().unwrap_or(dimension);
    path.split('_')
        .map(|word| {
            let mut letters = word.chars();
            let first = letters.next().map(|c| c.to_uppercase().to_string());
            first.unwrap_or_default() + letters.as_str()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn hyphenated(id: u128) -> String {
    let hex = format!("{id:032x}");
    let part = |from, to| hex.get(from..to).unwrap_or_default();
    format!(
        "{}-{}-{}-{}-{}",
        part(0, 8),
        part(8, 12),
        part(12, 16),
        part(16, 20),
        part(20, 32)
    )
}

fn hearts(health: f64, max: f64) -> String {
    let share = if max > 0.0 { health / max } else { 1.0 };
    let full = (1..=10)
        .filter(|i| f64::from(*i) - 0.5 <= share * 10.0)
        .count();
    format!(
        "&c{}&8{}",
        "\u{2764}".repeat(full),
        "\u{2764}".repeat(10 - full)
    )
}

fn game_mode(mode: u32) -> &'static str {
    match mode {
        1 => "Creative",
        2 => "Adventure",
        3 => "Spectator",
        _ => "Survival",
    }
}

/// One player as their board sees them. Lives for one update, on the player's world thread.
pub struct Viewer<'a, 'c> {
    ctx: &'a Ctx<'c>,
    app: &'a App,
    link: &'a Link,
    id: Uuid,
    /// Asked for and not answered yet.
    waiting: HashSet<String>,
    /// Filling the texts of a board, not choosing one.
    showing: bool,
    info: Option<PlayerInfo>,
    /// The players this one must not learn about, asked once.
    hidden: Option<Vec<Uuid>>,
}

impl<'a, 'c> Viewer<'a, 'c> {
    pub fn new(ctx: &'a Ctx<'c>, app: &'a App, link: &'a Link, id: Uuid) -> Self {
        Viewer {
            ctx,
            app,
            link,
            id,
            waiting: HashSet::new(),
            showing: false,
            info: None,
            hidden: None,
        }
    }

    fn info(&mut self) -> Result<PlayerInfo> {
        if let Some(info) = self.info {
            return Ok(info);
        }
        let info = Player::new(self.id).info()?;
        self.info = Some(info);
        Ok(info)
    }

    /// The dimension key of the world the player is in.
    pub fn dimension(&mut self) -> Result<String> {
        World(self.info()?.world).dimension()
    }

    fn hidden(&mut self) -> Result<&[Uuid]> {
        if self.hidden.is_none() {
            self.hidden = Some(Player::new(self.id).hidden()?);
        }
        Ok(self.hidden.as_deref().unwrap_or_default())
    }

    /// From here on the texts of the chosen board are filled, with answers fetched for it.
    pub fn show(&mut self) {
        self.showing = true;
    }

    /// Whether some value is still on its way.
    pub fn waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Players online that the viewer may know of, in all worlds or in their own.
    fn online(&mut self, same_world: bool) -> Result<usize> {
        let world = self.info()?.world;
        let ids: Vec<Uuid> = if same_world {
            let positions = Player::positions()?;
            let here = positions
                .iter()
                .filter(|p| (p.world.index, p.world.generation) == (world.index, world.generation));
            here.map(|p| p.player).collect()
        } else {
            Player::online()?.iter().map(|p| p.uuid()).collect()
        };
        let own = self.id.to_u128();
        let hidden: HashSet<u128> = self.hidden()?.iter().map(|id| id.to_u128()).collect();
        let arrivals = lock(&self.app.arrivals);
        let now = Instant::now();
        let seen = |id: &u128| !hidden.contains(id) && arrivals.counts(*id, now);
        Ok(ids
            .iter()
            .map(|id| id.to_u128())
            .filter(|id| *id == own || seen(id))
            .count())
    }

    fn health(&self, max: bool) -> Result<f64> {
        let entity = self.ctx.entity(self.id);
        if max {
            entity.max_health()
        } else {
            // A living player never reads as 0.
            entity.health().map(f64::ceil)
        }
    }

    fn statistic(&self, name: &str) -> Result<i32> {
        // The criteria form; other spellings are unknown to the server.
        let key = format!("minecraft.custom:minecraft.{name}");
        self.ctx.player(self.id).statistic(&key)
    }

    fn own(&mut self, name: &str) -> Option<Result<String>> {
        let number = |n: Result<f64>| n.map(|n| format!("{n:.0}"));
        Some(match name {
            "player_name" | "player_displayname" => raw::players::name(self.id),
            "player_uuid" => Ok(hyphenated(self.id.to_u128())),
            "player_level" => {
                let level = self.ctx.player(self.id).xp_level();
                level.map(|n| n.to_string())
            }
            "player_gamemode" => self.info().map(|i| game_mode(i.game_mode).to_owned()),
            "player_health" => number(self.health(false)),
            "player_maxhealth" => number(self.health(true)),
            "player_hearts" => self
                .health(false)
                .and_then(|h| Ok(hearts(h, self.health(true)?))),
            "player_ping" => self.info().map(|i| i.ping.max(0).to_string()),
            "player_kills" => self.statistic("player_kills").map(|n| n.to_string()),
            "player_deaths" => self.statistic("deaths").map(|n| n.to_string()),
            "player_world" => self.dimension(),
            "player_world_online" => self.online(true).map(|n| n.to_string()),
            "world" => self.dimension().map(|d| world_name(&d)),
            "server_online" => self.online(false).map(|n| n.to_string()),
            "server_maxplayers" => server::stats().map(|s| s.max_players.to_string()),
            _ => return None,
        })
    }

    /// The last answer of another plugin or the economy; asks for the next.
    fn fetched(&mut self, name: &str) -> Option<String> {
        let answer = lock(&self.link.answers).ask(name, !self.showing);
        if answer.is_none() {
            self.waiting.insert(name.to_owned());
        }
        answer.flatten()
    }
}

impl Source for Viewer<'_, '_> {
    fn value(&mut self, name: &str) -> Option<String> {
        match self.own(name) {
            Some(value) => value.ok(),
            None => self.fetched(name),
        }
    }

    fn pending(&self, name: &str) -> bool {
        self.waiting.contains(name)
    }

    fn permitted(&mut self, node: &str) -> bool {
        Player::new(self.id).has_permission(node).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_worlds() {
        assert_eq!(world_name("minecraft:the_end"), "The End");
        assert_eq!(world_name("islands:sky_blocks"), "Sky Blocks");
    }

    #[test]
    fn writes_ids_with_hyphens() {
        assert_eq!(hyphenated(1), "00000000-0000-0000-0000-000000000001");
    }

    #[test]
    fn draws_ten_hearts() {
        assert_eq!(hearts(20.0, 20.0), format!("&c{}&8", "\u{2764}".repeat(10)));
        assert_eq!(hearts(0.0, 20.0), format!("&c&8{}", "\u{2764}".repeat(10)));
        let half = "\u{2764}".repeat(5);
        assert_eq!(hearts(10.0, 20.0), format!("&c{half}&8{half}"));
    }
}
