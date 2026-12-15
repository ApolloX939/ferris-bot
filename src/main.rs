mod capture;
mod collect;
mod game;
mod guide;
mod news;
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

use capture::Capture;
use game::Game;
use settings::Settings;

/// Where the server's textures and models are kept, for viewers to draw with.
const MEDIA_CACHE: &str = "media-cache";

/// Where the server's latest news is kept.
const NEWS_FILE: &str = "news.txt";

/// Where recipes are kept, a file per game.
const RECIPES: &str = "recipes";

/// Where the raw screens of the crafting guide are kept.
const SCREENS: &str = "recipes/screens";

fn main() -> Result<(), Box<dyn Error>> {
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
    let mut capture = None;
    let interrupted = tokio::signal::ctrl_c();
    tokio::pin!(interrupted);
    loop {
        tokio::select! {
            // this also serves the viewers, so it has to keep being called
            event = bot.next_event() => match event? {
                Some(Event::Ready) => {
                    joined = true;
                    println!("-- joined {} as {}", settings.address, settings.name);
                    capture = wanted_capture(bot.session());
                    look(&mut bot, &mut capture).await?;
                }
                Some(Event::InventoryFormspecChanged) => look(&mut bot, &mut capture).await?,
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

/// The walk through the crafting guide, if this is a game the bot knows and
/// has no recipes for.
fn wanted_capture(session: &Session<SrpLogin>) -> Option<Capture> {
    let Some(game) = session
        .item_defs()
        .and_then(|items| Game::detect(items.names()))
    else {
        println!("-- not a game the bot can collect recipes from");
        return None;
    };
    println!("-- this server runs {}", game.id());
    (!storage::file(Path::new(RECIPES), game).exists()).then(Capture::default)
}

/// Saves the inventory screen and presses on to the next, if the walk is on.
async fn look(
    bot: &mut Client<SrpLogin>,
    capture: &mut Option<Capture>,
) -> Result<(), Box<dyn Error>> {
    let Some(walk) = capture else {
        return Ok(());
    };
    let Some(screen) = bot.session().inventory_formspec().map(str::to_owned) else {
        return Ok(());
    };
    let Some(shot) = walk.screen(&screen) else {
        return Ok(());
    };
    std::fs::create_dir_all(SCREENS)?;
    std::fs::write(format!("{SCREENS}/{}.formspec", shot.name), &screen)?;
    println!("-- saved screen {}", shot.name);
    if let Some(press) = shot.press {
        // the inventory screen is the form with no name
        bot.send_form_fields("", &press).await?;
    }
    Ok(())
}

/// Text from the server, without anything that could steer the terminal.
fn printable(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}
