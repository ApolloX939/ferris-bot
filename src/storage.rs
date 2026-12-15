//! Keeping what was collected, one JSON file per game.

use std::collections::{BTreeMap, BTreeSet};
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

/// A saved file, read back.
#[derive(serde::Deserialize)]
pub struct Loaded {
    pub recipes: Vec<Recipe>,
    pub usages: BTreeMap<String, Vec<usize>>,
}

impl Loaded {
    /// Which items fill each group ingredient. The file does not say, so it
    /// is worked out: an item is in a group if every recipe asking for the
    /// group counts as a usage of the item.
    pub fn groups(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut groups = BTreeMap::<String, BTreeSet<String>>::new();
        for (place, recipe) in self.recipes.iter().enumerate() {
            let named: BTreeSet<&str> = recipe
                .inputs
                .iter()
                .flatten()
                .map(|input| input.name.as_str())
                .collect();
            for &group in named.iter().filter(|name| name.starts_with("group:")) {
                // the items this recipe takes without asking by name
                let fills: BTreeSet<String> = self
                    .usages
                    .iter()
                    .filter(|(item, places)| {
                        places.contains(&place) && !named.contains(item.as_str())
                    })
                    .map(|(item, _)| item.clone())
                    .collect();
                groups
                    .entry(group.to_string())
                    .and_modify(|known| known.retain(|item| fills.contains(item)))
                    .or_insert(fills);
            }
        }
        groups
    }
}

/// Reads what was saved for `game`.
pub fn load(folder: &Path, game: Game) -> io::Result<Loaded> {
    let json = std::fs::read(file(folder, game))?;
    Ok(serde_json::from_slice(&json)?)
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

    fn recipe(inputs: &[&str], output: &str) -> Recipe {
        let stack = |name: &str| Stack {
            name: name.to_string(),
            count: 1,
        };
        Recipe {
            method: "Crafting".to_string(),
            width: 3,
            inputs: inputs.iter().map(|name| Some(stack(name))).collect(),
            outputs: vec![stack(output)],
        }
    }

    #[test]
    fn saved_recipes_are_loaded_with_the_groups_they_use() {
        let mut book = Book::default();
        book.add(recipe(&["group:wood", "a:nail"], "a:door"));
        book.add(recipe(&["group:wood", "a:coal"], "a:torch"));
        let groups = Groups::from(
            ["a:oak", "a:elm"].map(|item| (item.to_string(), ["wood".to_string()].into())),
        );
        let folder = std::env::temp_dir().join(format!("ferris-bot-load-{}", std::process::id()));

        save(&folder, Game::SkyblockZero, &book, &groups).expect("saved");
        let loaded = load(&folder, Game::SkyblockZero).expect("loaded");
        std::fs::remove_dir_all(&folder).expect("cleaned up");

        assert_eq!(loaded.recipes, book.recipes().cloned().collect::<Vec<_>>());
        // the nail and the coal go with only one of the two
        assert_eq!(
            loaded.groups()["group:wood"],
            ["a:elm", "a:oak"].map(String::from).into()
        );
    }
}
