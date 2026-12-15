//! Walking a game's crafting guide and keeping what it shows.

use ferris_luanti::prelude::*;

use crate::recipes::Book;

/// What to do after a screen.
pub enum Step {
    /// Nothing until the screen changes again.
    Wait,
    /// Answer the inventory screen with this.
    Press(Submission),
    /// All has been seen.
    Done(Book),
    /// The screen lacks something the walk cannot do without.
    Stuck(String),
}

/// A walk through the recipes of one inventory mod.
pub trait Collector {
    /// Takes the inventory screen as it now is.
    fn screen(&mut self, formspec: &str) -> Step;

    /// How many items have been looked up so far.
    fn items(&self) -> usize;
}
