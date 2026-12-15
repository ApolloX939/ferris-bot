//! What the command line asks for.

/// How to call the bot.
const USAGE: &str = "usage: ferris-bot [--plan ITEM [COUNT]]";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Join the server.
    Join,
    /// Say how to make an item.
    Plan { item: String, count: u32 },
}

/// Reads the arguments after the program's name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let args: Vec<String> = args.into_iter().collect();
    let plan = |item: &str, count| {
        Ok(Command::Plan {
            item: item.to_string(),
            count,
        })
    };
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => Ok(Command::Join),
        ["--plan", item] => plan(item, 1),
        ["--plan", item, count] => match count.parse() {
            Ok(count) if count > 0 => plan(item, count),
            _ => Err(USAGE.to_string()),
        },
        _ => Err(USAGE.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(|arg| arg.to_string()))
    }

    fn plan(item: &str, count: u32) -> Result<Command, String> {
        Ok(Command::Plan {
            item: item.to_string(),
            count,
        })
    }

    #[test]
    fn without_arguments_the_bot_joins() {
        assert_eq!(read(&[]), Ok(Command::Join));
    }

    #[test]
    fn an_item_can_be_planned_once_or_many_times() {
        assert_eq!(read(&["--plan", "a:blob"]), plan("a:blob", 1));
        assert_eq!(read(&["--plan", "a:blob", "12"]), plan("a:blob", 12));
    }

    #[test]
    fn anything_else_is_explained() {
        for bad in [
            &["--plan"][..],
            &["--plan", "a:blob", "0"],
            &["--plan", "a:blob", "some"],
            &["--plan", "a:blob", "1", "more"],
            &["a:blob"],
        ] {
            assert_eq!(read(bad), Err(USAGE.to_string()), "{bad:?}");
        }
    }
}
