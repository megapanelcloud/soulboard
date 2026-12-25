//! What players chose, as `data.json` keeps it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Data {
    /// Players who switched their scoreboard off, by UUID.
    #[serde(default)]
    pub hidden: BTreeSet<u128>,
}

impl Data {
    /// Returns whether it changed.
    pub fn set_hidden(&mut self, player: u128, hidden: bool) -> bool {
        if hidden {
            self.hidden.insert(player)
        } else {
            self.hidden.remove(&player)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_off_is_kept() {
        let mut data = Data::default();
        assert!(data.set_hidden(u128::MAX, true));
        assert!(!data.set_hidden(u128::MAX, true));
        let again: Data = serde_json::from_str(&serde_json::to_string(&data).unwrap()).unwrap();
        assert_eq!(again, data);
        assert!(data.set_hidden(u128::MAX, false));
        assert_eq!(data, Data::default());
    }
}
