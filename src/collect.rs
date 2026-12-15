//! Walking a game's crafting guide and keeping what it shows.

use std::error::Error;
use std::path::Path;

use ferris_luanti::prelude::*;

use crate::game::Game;
use crate::recipes::{Book, Groups};
use crate::storage;
use crate::walk::Walk;

/// Where recipes are kept, a file per game.
pub const FOLDER: &str = "recipes";

/// How many items between reports of progress.
const REPORT: usize = 50;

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

/// A collection under way.
pub struct Collecting {
    game: Game,
    collector: Box<dyn Collector>,
    /// The items looked up when progress was last reported.
    reported: usize,
}

impl Collecting {
    /// A collection for the server's game, if the bot knows the game and has
    /// no recipes for it yet.
    pub fn wanted(session: &Session<SrpLogin>) -> Option<Self> {
        let Some(game) = session
            .item_defs()
            .and_then(|items| Game::detect(items.names()))
        else {
            println!("-- not a game the bot can collect recipes from");
            return None;
        };
        println!("-- this server runs {}", game.id());
        let file = storage::file(Path::new(FOLDER), game);
        if file.exists() {
            println!("-- its recipes are already in {}", file.display());
            return None;
        }
        println!("-- collecting recipes; this takes a while");
        let collector = match game {
            Game::SkyblockZero => Box::new(Walk::default()),
        };
        Some(Self {
            game,
            collector,
            reported: 0,
        })
    }
}

/// Shows the collection the inventory screen and does what it asks, ending it
/// once all is seen.
pub async fn look(
    bot: &mut Client<SrpLogin>,
    collecting: &mut Option<Collecting>,
) -> Result<(), Box<dyn Error>> {
    let Some(under_way) = collecting else {
        return Ok(());
    };
    let Some(screen) = bot.session().inventory_formspec() else {
        return Ok(());
    };
    match under_way.collector.screen(screen) {
        Step::Wait => {}
        Step::Press(press) => {
            // the inventory screen is the form with no name
            bot.send_form_fields("", &press).await?;
            let items = under_way.collector.items();
            if items >= under_way.reported + REPORT {
                under_way.reported = items;
                println!("-- {items} items looked up");
            }
        }
        Step::Done(book) => {
            let folder = Path::new(FOLDER);
            storage::save(folder, under_way.game, &book, &groups(bot.session()))?;
            println!(
                "-- saved {} recipes from {} items to {}",
                book.recipes().count(),
                under_way.collector.items(),
                storage::file(folder, under_way.game).display()
            );
            *collecting = None;
        }
        Step::Stuck(why) => {
            println!("-- stopped collecting: {why}");
            *collecting = None;
        }
    }
    Ok(())
}

/// The groups of every item the server defines.
fn groups(session: &Session<SrpLogin>) -> Groups {
    let Some(items) = session.item_defs() else {
        return Groups::new();
    };
    items
        .names()
        .filter_map(|name| {
            let item = items.get(name).ok()??;
            let groups = item.groups.into_iter().filter(|(_, rating)| *rating != 0);
            Some((name.to_string(), groups.map(|(group, _)| group).collect()))
        })
        .collect()
}
