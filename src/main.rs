mod cli;
mod collect;
mod game;
mod guide;
mod news;
mod planner;
mod recipes;
mod settings;
mod storage;
mod walk;

use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use ferris_luanti::media_cache::DirMediaCache;
use ferris_luanti::prelude::*;
use ferris_luanti::viewer::{Options, Viewers};

use cli::Command;
use collect::Collecting;
use game::Game;
use settings::Settings;

/// Where the server's textures and models are kept, for viewers to draw with.
const MEDIA_CACHE: &str = "media-cache";

/// Where the server's latest news is kept.
const NEWS_FILE: &str = "news.txt";

fn main() -> Result<(), Box<dyn Error>> {
    match cli::parse(std::env::args().skip(1))? {
        Command::Join => join(),
        Command::Plan { item, count } => show_plan(&item, count),
    }
}

/// Says how to make an item from the recipes collected earlier.
fn show_plan(item: &str, count: u32) -> Result<(), Box<dyn Error>> {
    // the one game there are recipes for so far
    let folder = Path::new(collect::FOLDER);
    let saved = storage::load(folder, Game::SkyblockZero).map_err(|error| {
        let file = storage::file(folder, Game::SkyblockZero);
        format!(
            "could not read {} ({error}): run the bot once to collect recipes",
            file.display()
        )
    })?;
    print!(
        "{}",
        planner::plan(&saved.recipes, &saved.groups(), item, count)?
    );
    Ok(())
}

/// Joins the server with the settings from `.env`.
fn join() -> Result<(), Box<dyn Error>> {
    load_dotenv()?;
    let settings = Settings::read(|key| std::env::var(key).ok())?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(run(settings))
}

/// Adds what is in `.env`, if there is one, to the environment. Call it before
/// any other thread starts.
fn load_dotenv() -> Result<(), String> {
    match dotenvy::dotenv() {
        Ok(_) => Ok(()),
        Err(error) if error.not_found() => Ok(()),
        // the error itself would quote the bad line, which may hold the password
        Err(_) => Err("could not read .env: check its syntax".to_string()),
    }
}

/// Joins the server and stays until Ctrl+C or the server closes the
/// connection, printing the chat and serving viewers.
async fn run(settings: Settings) -> Result<(), Box<dyn Error>> {
    let mut config = Config::new(&settings.name);
    config.media_cache = Some(Arc::new(DirMediaCache::new(MEDIA_CACHE)?));
    let auth = SrpLogin::new(settings.password);
    // registers the account if the name is free
    let mut bot = Client::connect(&settings.address, config, auth).await?;

    // no token is given, so a new one is made each run, which a viewer on
    // another computer needs in order to take control
    let mut options = Options::default();
    options.address = settings.viewer_address;
    let viewers = Viewers::listen(options)?;
    viewers.watch(&mut bot);
    viewers.allow_control(true);
    println!(
        "-- viewers: connect to {} with token {}",
        viewers.address(),
        viewers.token()
    );

    let mut joined = false;
    let mut collecting = None;
    let interrupted = tokio::signal::ctrl_c();
    tokio::pin!(interrupted);
    loop {
        tokio::select! {
            // this also serves the viewers, so it has to keep being called
            event = bot.next_event() => match event? {
                Some(Event::Ready) => {
                    joined = true;
                    println!("-- joined {} as {}", settings.address, settings.name);
                    collecting = Collecting::wanted(bot.session());
                    collect::look(&mut bot, &mut collecting).await?;
                }
                Some(Event::InventoryFormspecChanged) => {
                    collect::look(&mut bot, &mut collecting).await?;
                }
                Some(Event::Denied { reason, custom_reason, .. }) => {
                    return Err(format!("refused: {reason:?} {}", printable(&custom_reason)).into());
                }
                Some(Event::Chat { message, .. }) => {
                    println!("{}", printable(&unescape_enriched(&message)));
                }
                Some(Event::Died) => bot.respawn().await?,
                Some(Event::ShowFormspec { formname, formspec }) => {
                    if let Some(news) = news::read(&formname, &formspec) {
                        news::save(Path::new(NEWS_FILE), &news.text)?;
                        bot.send_form_fields(&formname, &news.close).await?;
                        println!("-- saved the server news to {NEWS_FILE} and closed it");
                    }
                }
                Some(_) => {}
                None if !joined => return Err("could not join".into()),
                None => {
                    println!("-- the server closed the connection");
                    return Ok(());
                }
            },
            result = &mut interrupted => {
                result?;
                break;
            }
        }
    }
    bot.disconnect().await?;
    Ok(())
}

/// Text from the server, without anything that could steer the terminal.
fn printable(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}
