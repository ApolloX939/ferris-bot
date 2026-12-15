//! Closing the popup that the `server_news` mod opens on join.

use ferris_luanti::prelude::*;

/// The answer that closes the form, if it is the news.
pub fn close(formname: &str, formspec: &str) -> Option<Submission> {
    if formname != "news" {
        return None;
    }
    Form::new(Formspec::parse(formspec)).press("exit")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `server_news` builds it.
    const NEWS: &str = "size[12,8.25]button_exit[-0.05,7.8;2,1;exit;Close]\
                        textarea[0.25,0;12.1,9;news;;No current news.]";

    #[test]
    fn the_news_is_closed_with_its_button() {
        let answer = close("news", NEWS).expect("an answer");
        assert_eq!(answer.fields["exit"], "Close");
        assert!(answer.quits());
    }

    #[test]
    fn other_forms_are_left_alone() {
        assert!(close("shop", NEWS).is_none());
        // an empty form asks to close it, which needs no answer
        assert!(close("news", "").is_none());
    }
}
