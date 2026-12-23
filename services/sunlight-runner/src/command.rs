extern crate alloc;

use alloc::{string::String, vec::Vec};

pub const MAX_INPUT: usize = 768;
const MAX_WORDS: usize = 8;
const MAX_ARGUMENT: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    UnclosedQuote,
    TooManyWords,
    WordTooLong,
}

fn word(input: &str, partial: bool) -> Result<(String, usize), ParseError> {
    let mut chars = input.char_indices().peekable();
    let mut output = String::new();
    let mut quote = None;
    while let Some((offset, ch)) = chars.next() {
        match (quote, ch) {
            (None, c) if c.is_ascii_whitespace() => return Ok((output, offset)),
            (None, '\'' | '"') => quote = Some(ch),
            (Some(delimiter), c) if c == delimiter => quote = None,
            (None | Some('"'), '\\')
                if chars.peek().is_some_and(|(_, c)| {
                    matches!(c, '"' | '\\') || (quote.is_none() && c.is_ascii_whitespace())
                }) =>
            {
                output.push(chars.next().unwrap().1);
            }
            _ => output.push(ch),
        }
    }
    if quote.is_some() && !partial {
        return Err(ParseError::UnclosedQuote);
    }
    Ok((output, input.len()))
}

pub fn parse(mut input: &str) -> Result<Vec<String>, ParseError> {
    let mut words = Vec::new();
    loop {
        input = input.trim_start_matches(|ch: char| ch.is_ascii_whitespace());
        if input.is_empty() {
            return Ok(words);
        }
        if words.len() == MAX_WORDS {
            return Err(ParseError::TooManyWords);
        }
        let (value, end) = word(input, false)?;
        let limit = if words.is_empty() { 255 } else { MAX_ARGUMENT };
        if value.len() > limit {
            return Err(ParseError::WordTooLong);
        }
        words.push(value);
        input = &input[end..];
    }
}

pub fn first(input: &str) -> (String, &str) {
    let input = input.trim_start_matches(|ch: char| ch.is_ascii_whitespace());
    let (value, end) = word(input, true).unwrap_or_default();
    (value, &input[end..])
}

pub fn replace_first(value: &str, suffix: &str) -> Option<String> {
    let mut output = String::new();
    if value
        .chars()
        .any(|ch| ch.is_ascii_whitespace() || matches!(ch, '\'' | '"' | '\\'))
    {
        output.push('"');
        for ch in value.chars() {
            if matches!(ch, '"' | '\\') {
                output.push('\\');
            }
            output.push(ch);
        }
        output.push('"');
    } else {
        output.push_str(value);
    }
    output.push_str(suffix);
    (output.len() < MAX_INPUT).then_some(output)
}

pub fn expand_home(value: &str, home: Option<&str>) -> Option<String> {
    if value == "~" || value.starts_with("~/") {
        let home = home.filter(|home| home.starts_with('/'))?;
        let mut path = String::from(home.trim_end_matches('/'));
        path.push_str(if value == "~" { "/" } else { &value[1..] });
        Some(path)
    } else {
        Some(String::from(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_argv_keeps_quoted_unicode_empty_args_and_shell_metacharacters() {
        assert_eq!(
            parse(r#""/home/user/é app" "" 'two words' ; | $HOME C:\bin"#).unwrap(),
            [
                "/home/user/é app",
                "",
                "two words",
                ";",
                "|",
                "$HOME",
                r"C:\bin"
            ]
        );
        assert_eq!(parse("'unfinished"), Err(ParseError::UnclosedQuote));
        assert_eq!(parse("a b c d e f g h i"), Err(ParseError::TooManyWords));
    }

    #[test]
    fn completion_requotes_only_the_first_word() {
        assert_eq!(first(r#""~/My T"#), (String::from("~/My T"), ""));
        let (_, suffix) = first(r#""~/My T" --open "do not rewrite""#);
        let replaced = replace_first(r#"~/My Tools/"a\b""#, suffix).unwrap();
        assert_eq!(
            parse(&replaced).unwrap(),
            [r#"~/My Tools/"a\b""#, "--open", "do not rewrite"]
        );
        assert_eq!(
            expand_home("~/My Tools/", Some("/home/person")).as_deref(),
            Some("/home/person/My Tools/")
        );
        assert_eq!(expand_home("~/private", None), None);
    }
}
