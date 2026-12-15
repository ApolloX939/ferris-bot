//! Telling which game a server runs. The protocol does not name it, so it is
//! worked out from the items the server defines.

/// A game the bot can collect recipes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    SkyblockZero,
}

impl Game {
    /// The game that defines these items, if it is one the bot knows.
    pub fn detect<'a>(items: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        items
            .into_iter()
            .any(|item| item == "sbz_resources:core_dust")
            .then_some(Self::SkyblockZero)
    }

    /// The game's own name for itself.
    pub fn id(self) -> &'static str {
        match self {
            Self::SkyblockZero => "skyblock_zero",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skyblock_zero_is_known_by_its_core_dust() {
        let items = ["default:dirt", "sbz_resources:core_dust"];
        assert_eq!(Game::detect(items), Some(Game::SkyblockZero));
        assert_eq!(Game::SkyblockZero.id(), "skyblock_zero");
    }

    #[test]
    fn another_game_is_not_guessed_at() {
        assert_eq!(Game::detect(["default:dirt", "sbz_like:core_dust"]), None);
        assert_eq!(Game::detect([]), None);
    }
}
