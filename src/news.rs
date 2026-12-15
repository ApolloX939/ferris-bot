//! The popup that the `server_news` mod opens on join: what it says, and how
//! to close it.

use std::io;
use std::path::Path;

use ferris_luanti::prelude::*;

/// The news popup, read.
pub struct News {
    pub text: String,
    /// The answer that closes the popup.
    pub close: Submission,
}

/// Reads the form, if it is the news.
pub fn read(formname: &str, formspec: &str) -> Option<News> {
    if formname != "news" {
        return None;
    }
    let close = Form::new(Formspec::parse(formspec)).press("exit")?;
    // the text box is a field, so its text is part of the answer
    let text = close.fields.get("news")?.clone();
    Some(News { text, close })
}

/// Writes the news over what was saved before.
pub fn save(file: &Path, text: &str) -> io::Result<()> {
    std::fs::write(file, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `server_news` builds it, with the text escaped for a formspec.
    const NEWS: &str = concat!(
        "size[12,8.25]button_exit[-0.05,7.8;2,1;exit;Close]",
        r"textarea[0.25,0;12.1,9;news;;Rules\; be kind\, \[please\].",
        "\nHave fun.]",
    );

    #[test]
    fn the_news_is_read_and_closed_with_its_button() {
        let news = read("news", NEWS).expect("the news");
        assert_eq!(news.text, "Rules; be kind, [please].\nHave fun.");
        assert_eq!(news.close.fields["exit"], "Close");
        assert!(news.close.quits());
    }

    #[test]
    fn other_forms_are_left_alone() {
        assert!(read("shop", NEWS).is_none());
        // an empty form asks to close it, which needs no answer
        assert!(read("news", "").is_none());
    }

    #[test]
    fn saving_replaces_the_older_news() {
        let file = std::env::temp_dir().join(format!("ferris-bot-news-{}", std::process::id()));
        save(&file, "old and longer").expect("saved");
        save(&file, "new").expect("saved");
        let text = std::fs::read_to_string(&file).expect("written");
        std::fs::remove_file(&file).expect("cleaned up");
        assert_eq!(text, "new");
    }
}
