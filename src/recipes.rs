//! The recipes collected from a game, and the usages that follow from them.

use std::collections::{BTreeMap, BTreeSet};

/// An ingredient may name groups instead of an item, as in `group:wood,fuel`.
const GROUP: &str = "group:";

/// So many of an item, or of any item in some groups.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Stack {
    pub name: String,
    pub count: u16,
}

/// One way to make something.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Recipe {
    /// How it is made, such as `normal` or `crushing`.
    pub method: String,
    /// How many ingredient slots make a row.
    pub width: u8,
    /// The ingredient slots row by row, `None` for an empty one.
    pub inputs: Vec<Option<Stack>>,
    pub outputs: Vec<Stack>,
}

/// Which groups each item is in.
pub type Groups = BTreeMap<String, BTreeSet<String>>;

/// Recipes, each kept once, in a settled order.
#[derive(Debug, Default)]
pub struct Book {
    recipes: BTreeSet<Recipe>,
}

impl Book {
    pub fn add(&mut self, recipe: Recipe) {
        self.recipes.insert(recipe);
    }

    pub fn recipes(&self) -> impl Iterator<Item = &Recipe> {
        self.recipes.iter()
    }

    /// For each item, the places in [`recipes`](Self::recipes) of those that
    /// take it as an ingredient.
    pub fn usages(&self, groups: &Groups) -> BTreeMap<String, Vec<usize>> {
        let mut usages = BTreeMap::<String, Vec<usize>>::new();
        for (place, recipe) in self.recipes().enumerate() {
            let items: BTreeSet<&str> = recipe
                .inputs
                .iter()
                .flatten()
                .flat_map(|input| items_for(&input.name, groups))
                .collect();
            for item in items {
                usages.entry(item.to_string()).or_default().push(place);
            }
        }
        usages
    }
}

/// The items an ingredient can be filled with.
fn items_for<'a>(ingredient: &'a str, groups: &'a Groups) -> Vec<&'a str> {
    match ingredient.strip_prefix(GROUP) {
        Some(wanted) => groups
            .iter()
            .filter(|(_, of)| wanted.split(',').all(|group| of.contains(group)))
            .map(|(item, _)| item.as_str())
            .collect(),
        None => vec![ingredient],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(inputs: &[&str], output: &str) -> Recipe {
        let stack = |name: &str| Stack {
            name: name.to_string(),
            count: 1,
        };
        Recipe {
            method: "normal".to_string(),
            width: 3,
            inputs: inputs
                .iter()
                .map(|name| (!name.is_empty()).then(|| stack(name)))
                .collect(),
            outputs: vec![stack(output)],
        }
    }

    fn book(recipes: &[Recipe]) -> Book {
        let mut book = Book::default();
        recipes.iter().for_each(|r| book.add(r.clone()));
        book
    }

    #[test]
    fn a_recipe_seen_twice_is_kept_once() {
        let planks = recipe(&["a:log"], "a:planks");
        assert_eq!(book(&[planks.clone(), planks]).recipes().count(), 1);
    }

    #[test]
    fn a_usage_is_listed_once_for_each_ingredient() {
        let book = book(&[
            recipe(&["a:log"], "a:planks"),
            recipe(&["a:planks", "", "a:planks"], "a:stick"),
        ]);
        let usages = book.usages(&Groups::new());
        assert_eq!(usages.len(), 2);
        assert_eq!(usages["a:log"], [0]);
        assert_eq!(usages["a:planks"], [1]);
    }

    #[test]
    fn a_group_ingredient_is_a_usage_of_every_item_in_all_its_groups() {
        let groups = Groups::from(
            [
                ("a:oak", vec!["wood", "fuel"]),
                ("a:iron_wood", vec!["wood"]),
                ("a:coal", vec!["fuel"]),
            ]
            .map(|(item, of)| (item.to_string(), of.into_iter().map(String::from).collect())),
        );
        let book = book(&[recipe(&["group:wood,fuel"], "a:torch")]);
        let usages = book.usages(&groups);
        assert_eq!(usages.keys().collect::<Vec<_>>(), ["a:oak"]);
    }
}
