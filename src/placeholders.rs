//! `%soulboard_scoreboard%` and `%soulboard_ishidden%`, answered from memory.

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::services::{self, ServicePriority};

use crate::app::{App, lock};

fn value(params: &str, board: Option<String>, hidden: bool) -> Option<String> {
    match params.to_ascii_lowercase().as_str() {
        "scoreboard" => Some(board.unwrap_or_else(|| "none".to_owned())),
        "ishidden" => Some(hidden.to_string()),
        _ => None,
    }
}

pub fn register(app: &Arc<App>) -> Result<()> {
    let app = Arc::clone(app);
    services::register_placeholders(
        "soulboard",
        ServicePriority::Normal,
        move |player, params| {
            let id = player?.to_u128();
            let link = lock(&app.sessions).get(&id).map(|s| Arc::clone(&s.link));
            let board = link.and_then(|l| lock(&l.shown).clone());
            value(params, board, app.store.hidden(id))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_as_simplescore_does() {
        assert_eq!(value("scoreboard", None, false).as_deref(), Some("none"));
        assert_eq!(
            value("Scoreboard", Some("a".into()), false).as_deref(),
            Some("a")
        );
        assert_eq!(value("isHidden", None, true).as_deref(), Some("true"));
        assert_eq!(value("other", None, true), None);
    }
}
