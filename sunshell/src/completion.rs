use crate::shellenv::ShellEnv;
use alloc::{format, string::String};
use sunlight_libc as libc;

fn word(line: &str) -> Option<(String, bool, Option<char>)> {
    let mut token = String::new();
    let mut quote = None;
    let mut first = true;
    let mut active = false;
    let mut chars = line.chars().peekable();
    while let Some(character) = chars.next() {
        match (quote, character) {
            (Some('\''), '\'') | (Some('"'), '"') => quote = None,
            (None, '\'' | '"') => {
                active = true;
                quote = Some(character);
            }
            (None | Some('"'), '\\') => {
                let next = *chars.peek()?;
                if quote.is_none() || matches!(next, '$' | '`' | '"' | '\\') {
                    token.push(chars.next()?);
                } else {
                    token.push(character);
                }
                active = true;
            }
            (None, ' ' | '\t') => {
                first &= !active;
                active = false;
                token.clear();
            }
            (None, ';' | '|' | '&' | '(' | ')' | '<' | '>' | '#' | '=' | '~' | '*' | '?')
            | (None | Some('"'), '$' | '`') => return None,
            (_, other) if !other.is_control() => {
                active = true;
                token.push(other);
            }
            _ => return None,
        }
    }
    Some((token, first, quote))
}

fn append_escaped(output: &mut String, suffix: &str, quote: Option<char>) {
    for character in suffix.chars() {
        match quote {
            Some('\'') if character == '\'' => {
                output.push_str("'\\''");
                continue;
            }
            Some('"') if matches!(character, '$' | '`' | '"' | '\\') => output.push('\\'),
            None if !character.is_alphanumeric() && !matches!(character, '/' | '.' | '-' | '_') => {
                output.push('\\');
            }
            _ => {}
        }
        output.push(character);
    }
}

fn absolute(cwd: &str, directory: &str) -> String {
    if directory.starts_with('/') {
        String::from(directory)
    } else {
        format!("{}/{}", cwd.trim_end_matches('/'), directory)
    }
}

pub fn suffix(line: &str, cwd: &str, env: &ShellEnv) -> Option<String> {
    let (token, first, quote) = word(line)?;
    let command = first && !token.contains('/');
    if command && token.is_empty() {
        return None;
    }
    let (directory, prefix) = token
        .rfind('/')
        .map_or(("", token.as_str()), |split| token.split_at(split + 1));
    let mut page = [0; libc::DIRECTORY_PAGE_BYTES];
    let mut matches = Matches::default();
    let mut scan = |directory: &str| {
        let path = absolute(cwd, directory);
        libc::visit_directory_v1(path.as_bytes(), &mut page, |record| {
            let folder = record.kind == libc::FT_DIR;
            let Ok(name) = core::str::from_utf8(record.name) else {
                return true;
            };
            if (command && folder)
                || !name.starts_with(prefix)
                || (name.starts_with('.') && !prefix.starts_with('.'))
                || matches!(name, "." | "..")
                || name.chars().any(char::is_control)
            {
                return true;
            }
            if command {
                let candidate = format!("{}/{}", path.trim_end_matches('/'), name);
                if !libc::with_native_path(candidate.as_bytes(), libc::stat_v1)
                    .is_ok_and(|stat| stat.file_type == libc::FT_FILE && stat.mode & 0o111 != 0)
                {
                    return true;
                }
            }
            matches.add(name, folder);
            true
        })
    };
    if command {
        for directory in env.path_entries() {
            match scan(directory) {
                Ok(()) | Err(libc::Errno::NoEntry | libc::Errno::NotDir | libc::Errno::Access) => {}
                Err(_) => return None,
            }
        }
    } else {
        scan(directory).ok()?;
    }
    matches.suffix(prefix, quote)
}

#[derive(Default)]
struct Matches {
    common: Option<String>,
    folder: bool,
    multiple: bool,
}

impl Matches {
    fn add(&mut self, name: &str, folder: bool) {
        if let Some(common) = &mut self.common {
            if common != name {
                let mut same = common
                    .bytes()
                    .zip(name.bytes())
                    .take_while(|(left, right)| left == right)
                    .count();
                while !common.is_char_boundary(same) {
                    same -= 1;
                }
                common.truncate(same);
                self.multiple = true;
            }
        } else {
            self.common = Some(String::from(name));
            self.folder = folder;
        }
    }

    fn suffix(self, prefix: &str, quote: Option<char>) -> Option<String> {
        let common = self.common?;
        let mut output = String::new();
        append_escaped(&mut output, common.strip_prefix(prefix)?, quote);
        if !self.multiple {
            if self.folder {
                output.push('/');
            } else {
                if let Some(quote) = quote {
                    output.push(quote);
                }
                output.push(' ');
            }
        }
        Some(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_quoted_and_escaped_names() {
        assert_eq!(word("cat 'a b/ف").unwrap().0, "a b/ف");
        assert_eq!(word("cat a\\ b/ف").unwrap().0, "a b/ف");
        assert!(word("cat $(echo").is_none());
        let mut matches = Matches::default();
        matches.add("a b'ف", false);
        assert_eq!(
            matches.suffix("a", Some('\'')).as_deref(),
            Some(" b'\\''ف' ")
        );
    }

    #[test]
    fn common_prefix_ends_at_a_utf8_boundary() {
        let mut matches = Matches::default();
        matches.add("prefix-ف", false);
        matches.add("prefix-ن", false);
        assert_eq!(matches.suffix("pre", None).as_deref(), Some("fix-"));
    }
}
