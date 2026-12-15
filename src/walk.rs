//! Looking up every item of every category in the `sbz_ui` crafting guide.

use std::collections::{HashSet, VecDeque};

use ferris_luanti::prelude::*;

use crate::collect::{Collector, Step};
use crate::guide::{self, Screen};
use crate::recipes::Book;

/// What the screen must show before the walk goes on.
#[derive(Debug, Default)]
enum Waiting {
    /// Any screen with the tab that opens the guide.
    #[default]
    Start,
    Guide,
    Category(String),
    Page(u32),
    /// One alternative of an item's recipes.
    Item {
        item: String,
        index: u32,
    },
    Nothing,
}

#[derive(Default)]
pub struct Walk {
    waiting: Waiting,
    /// The categories still to go through.
    categories: VecDeque<String>,
    /// Items looked up, as many are in more than one category.
    seen: HashSet<String>,
    book: Book,
}

impl Collector for Walk {
    fn screen(&mut self, formspec: &str) -> Step {
        let screen = guide::read(formspec);
        match &self.waiting {
            Waiting::Start => match &screen.guide_tab {
                Some(tab) => {
                    let tab = tab.clone();
                    self.waiting = Waiting::Guide;
                    press(formspec, &tab)
                }
                None => Step::Wait,
            },
            Waiting::Guide if screen.on_guide => {
                self.categories = screen.categories.iter().cloned().collect();
                // pressing the selected category would change nothing, so
                // it is left until another one has been selected
                if let Some(selected) = &screen.selected_category
                    && let Some(place) = self.categories.iter().position(|c| c == selected)
                    && let Some(selected) = self.categories.remove(place)
                {
                    self.categories.push_back(selected);
                }
                self.next_category(formspec)
            }
            Waiting::Category(category)
                if screen.selected_category.as_ref() == Some(category) && screen.page.0 == 1 =>
            {
                self.next_item(formspec, &screen)
            }
            Waiting::Page(page) if screen.page.0 == *page => self.next_item(formspec, &screen),
            Waiting::Item { item, index } => {
                let (item, index) = (item.clone(), *index);
                self.look_at(formspec, &screen, item, index)
            }
            _ => Step::Wait,
        }
    }

    fn items(&self) -> usize {
        self.seen.len()
    }
}

impl Walk {
    /// Takes note of the recipe shown, then moves on.
    fn look_at(&mut self, formspec: &str, screen: &Screen, item: String, index: u32) -> Step {
        let Some(shown) = screen.selected.as_ref().filter(|s| s.item == item) else {
            return Step::Wait;
        };
        // clicking the item shown turns between recipes and usages
        if shown.usage {
            return press_item(formspec, screen, &item);
        }
        if shown.index != index {
            return Step::Wait;
        }
        if let Some(recipe) = &shown.recipe {
            self.book.add(recipe.clone());
        }
        if shown.index >= shown.total {
            return self.next_item(formspec, screen);
        }
        match &screen.next_recipe {
            Some(next) => {
                self.waiting = Waiting::Item {
                    item,
                    index: index + 1,
                };
                press(formspec, next)
            }
            None => Step::Stuck(format!("no way to the next recipe of {item}")),
        }
    }

    /// The next item on this page, else the next page, else the next category.
    fn next_item(&mut self, formspec: &str, screen: &Screen) -> Step {
        if let Some((item, button)) = screen.items.iter().find(|(i, _)| !self.seen.contains(i)) {
            self.seen.insert(item.clone());
            self.waiting = Waiting::Item {
                item: item.clone(),
                index: 1,
            };
            return press(formspec, button);
        }
        let (page, pages) = screen.page;
        if page < pages {
            return match &screen.next_page {
                Some(next) => {
                    self.waiting = Waiting::Page(page + 1);
                    press(formspec, next)
                }
                None => Step::Stuck(format!("no way past page {page} of {pages}")),
            };
        }
        self.next_category(formspec)
    }

    fn next_category(&mut self, formspec: &str) -> Step {
        let Some(category) = self.categories.pop_front() else {
            self.waiting = Waiting::Nothing;
            return Step::Done(std::mem::take(&mut self.book));
        };
        let button = format!("category_{category}");
        self.waiting = Waiting::Category(category);
        press(formspec, &button)
    }
}

/// The answer that presses `button` on the screen.
fn press(formspec: &str, button: &str) -> Step {
    match Form::new(Formspec::parse(formspec)).press(button) {
        Some(answer) => Step::Press(answer),
        None => Step::Stuck(format!("there is no button {button}")),
    }
}

fn press_item(formspec: &str, screen: &Screen, item: &str) -> Step {
    match screen.items.iter().find(|(i, _)| i == item) {
        Some((_, button)) => press(formspec, button),
        None => Step::Stuck(format!("{item} is no longer on the page")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::tests::{screen, showing};

    fn pressed(walk: &mut Walk, formspec: &str) -> Submission {
        match walk.screen(formspec) {
            Step::Press(press) => press,
            Step::Wait => panic!("waited"),
            Step::Done(_) => panic!("done"),
            Step::Stuck(why) => panic!("{why}"),
        }
    }

    fn slot(item: &str) -> String {
        format!("item_image_button[0,0;1,1;{item};g;]")
    }

    fn shows(item: &str, index: u32, total: u32, ingredient: &str) -> String {
        showing(item, "Result", index, total, &slot(ingredient))
    }

    /// Opens the guide and picks the first category, on two items.
    fn started() -> Walk {
        let mut walk = Walk::default();
        assert!(
            pressed(&mut walk, &screen("", (1, 1)))
                .fields
                .contains_key("tab")
        );
        // the category already selected would answer nothing, so it goes last
        let press = pressed(&mut walk, &screen("", (1, 1)));
        assert!(press.fields.contains_key("category_nodes"));
        walk
    }

    /// The list, with the other category now selected.
    fn nodes(page: (u32, u32)) -> String {
        screen("", page)
            .replace(
                "[0,0;1,1;sbz_resources:core_dust",
                "[0,0;0.8,0.8;sbz_resources:core_dust",
            )
            .replace(
                "[1,0;0.8,0.8;sbz_resources:stone",
                "[1,0;1,1;sbz_resources:stone",
            )
    }

    #[test]
    fn each_item_and_each_of_its_recipes_is_looked_up() {
        let mut walk = started();
        // the screen from before the press is let pass
        assert!(matches!(walk.screen(&screen("", (1, 1))), Step::Wait));
        assert!(pressed(&mut walk, &nodes((1, 1))).fields.contains_key("i1"));
        assert!(matches!(walk.screen(&nodes((1, 1))), Step::Wait));

        let first = shows("a:one", 1, 2, "a:x");
        assert!(pressed(&mut walk, &first).fields.contains_key("nr"));
        // seen already: pressing again would skip a recipe
        assert!(matches!(walk.screen(&first), Step::Wait));
        let second = shows("a:one", 2, 2, "a:y");
        assert!(pressed(&mut walk, &second).fields.contains_key("i2"));
        assert_eq!(walk.items(), 2);
        assert_eq!(walk.book.recipes().count(), 2);
    }

    #[test]
    fn usages_are_turned_back_to_recipes() {
        let mut walk = started();
        pressed(&mut walk, &nodes((1, 1)));
        let usage = showing("a:one", "Ingredient", 1, 4, &slot("a:one"));
        assert!(pressed(&mut walk, &usage).fields.contains_key("i1"));
        assert_eq!(walk.book.recipes().count(), 0);
    }

    #[test]
    fn pages_then_categories_then_done() {
        let mut walk = started();
        pressed(&mut walk, &nodes((1, 2)));
        pressed(
            &mut walk,
            &shows("a:one", 1, 1, "a:x").replace("of \x1bF1", "of \x1bF2"),
        );
        let last = shows("a:two", 1, 1, "a:x").replace("of \x1bF1", "of \x1bF2");
        assert!(pressed(&mut walk, &last).fields.contains_key("np"));
        // both items of the second page are known: on to the other category
        let second = nodes((2, 2));
        assert!(
            pressed(&mut walk, &second)
                .fields
                .contains_key("category_most")
        );
        let Step::Done(book) = walk.screen(&screen("", (1, 1))) else {
            panic!("not done");
        };
        assert_eq!(book.recipes().count(), 2);
    }

    #[test]
    fn a_missing_button_stops_the_walk() {
        let mut walk = started();
        pressed(&mut walk, &nodes((1, 1)));
        // two recipes, but no arrow to the second
        let screen = shows("a:one", 1, 2, "a:x").replace(";nr;", ";;");
        let screen = screen.replace("ui_dir_icon.png;;]", "other.png;;]");
        assert!(matches!(walk.screen(&screen), Step::Stuck(_)));
    }
}
