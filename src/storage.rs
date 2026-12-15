//! Keeping what was collected, one JSON file per game.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::game::Game;
use crate::recipes::{Book, Groups, Recipe};

#[derive(serde::Serialize)]
struct Saved<'a> {
    game: &'a str,
    recipes: Vec<&'a Recipe>,
    usages: BTreeMap<String, Vec<usize>>,
}

/// Where the file for `game` is, under `folder`.
pub fn file(folder: &Path, game: Game) -> PathBuf {
    folder.join(format!("{}.json", game.id()))
}

/// Writes the recipes and the usages that follow from them.
pub fn save(folder: &Path, game: Game, book: &Book, groups: &Groups) -> io::Result<()> {
    let saved = Saved {
        game: game.id(),
        recipes: book.recipes().collect(),
        usages: book.usages(groups),
    };
    let json = serde_json::to_vec_pretty(&saved)?;
    std::fs::create_dir_all(folder)?;
    // written aside first, so that a run cut short leaves no half a file
    let partial = file(folder, game).with_extension("partial");
    std::fs::write(&partial, json)?;
    std::fs::rename(partial, file(folder, game))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipes::Stack;

    #[test]
    fn a_game_has_its_own_file() {
        assert_eq!(
            file(Path::new("recipes"), Game::SkyblockZero),
            Path::new("recipes").join("skyblock_zero.json")
        );
    }

    #[test]
    fn what_is_saved_can_be_read_back() {
        let stack = |name: &str, count| Stack {
            name: name.to_string(),
            count,
        };
        let mut book = Book::default();
        book.add(Recipe {
            method: "normal".to_string(),
            width: 2,
            inputs: vec![Some(stack("a:log", 1)), None],
            outputs: vec![stack("a:planks", 4)],
        });
        let folder = std::env::temp_dir().join(format!("ferris-bot-test-{}", std::process::id()));

        save(&folder, Game::SkyblockZero, &book, &Groups::new()).expect("saved");
        let text = std::fs::read_to_string(file(&folder, Game::SkyblockZero)).expect("written");
        std::fs::remove_dir_all(&folder).expect("cleaned up");

        let read: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(
            read,
            serde_json::json!({
                "game": "skyblock_zero",
                "recipes": [{
                    "method": "normal",
                    "width": 2,
                    "inputs": [{"name": "a:log", "count": 1}, null],
                    "outputs": [{"name": "a:planks", "count": 4}],
                }],
                "usages": {"a:log": [0]},
            })
        );
    }
}
