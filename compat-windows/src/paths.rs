//! Translate to a root selector and relative components only. A VFS broker
//! must independently retain and authorize the selected directory for each op.
use alloc::{string::String, vec::Vec};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Root {
    Bundle,
    Data,
    Temp,
    Home,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Path {
    root: Root,
    relative: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Unsupported,
    Escape,
    Invalid,
    TooLong,
}

impl Default for Path {
    fn default() -> Self {
        Self {
            root: Root::Bundle,
            relative: "Program".into(),
        }
    }
}

impl Path {
    pub fn root(&self) -> Root {
        self.root
    }
    pub fn relative(&self) -> &str {
        &self.relative
    }

    pub fn resolve(&self, input: &str) -> Result<Self, Error> {
        if input.is_empty() {
            return Err(Error::Invalid);
        }
        if input.len() > 4096 {
            return Err(Error::TooLong);
        }
        let expanded = expand(input)?;
        let text = expanded.replace('\\', "/");
        if text.starts_with("//") {
            return Err(Error::Unsupported);
        }
        let (root, tail, relative) = if text.as_bytes().get(1) == Some(&b':') {
            let root = match text.as_bytes()[0].to_ascii_uppercase() {
                b'C' => Root::Bundle,
                b'D' => Root::Data,
                b'T' => Root::Temp,
                b'H' => Root::Home,
                _ => return Err(Error::Unsupported),
            };
            (
                root,
                text[2..].strip_prefix('/').ok_or(Error::Unsupported)?,
                false,
            )
        } else {
            (self.root, text.as_str(), !text.starts_with('/'))
        };
        let mut parts: Vec<_> = if relative {
            self.relative.split('/').filter(|s| !s.is_empty()).collect()
        } else {
            Vec::new()
        };
        for part in tail.split('/') {
            match part {
                "" | "." => continue,
                ".." => {
                    parts.pop().ok_or(Error::Escape)?;
                }
                _ => {
                    if part.len() > 255
                        || part.ends_with([' ', '.'])
                        || part
                            .chars()
                            .any(|c| c.is_control() || r#":*?"<>|"#.contains(c))
                    {
                        return Err(Error::Invalid);
                    }
                    let stem = part
                        .split('.')
                        .next()
                        .unwrap_or("")
                        .trim_end()
                        .to_ascii_uppercase();
                    if matches!(
                        stem.as_str(),
                        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
                    ) || matches!(
                        stem.as_bytes(),
                        [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
                    ) {
                        return Err(Error::Unsupported);
                    }
                    parts.push(part)
                }
            }
        }
        let relative = parts.join("/");
        if relative.len() > 4095 {
            return Err(Error::TooLong);
        }
        Ok(Self { root, relative })
    }
}

fn expand(mut input: &str) -> Result<String, Error> {
    let mut out = String::new();
    while let Some((prefix, rest)) = input.split_once('%') {
        out.push_str(prefix);
        let (name, tail) = rest.split_once('%').ok_or(Error::Invalid)?;
        out.push_str(match name.to_ascii_uppercase().as_str() {
            "TEMP" | "TMP" => "T:\\",
            "APPDATA" | "LOCALAPPDATA" => "D:\\",
            "USERPROFILE" => "H:\\",
            _ => return Err(Error::Unsupported),
        });
        input = tail;
    }
    out.push_str(input);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drives_and_relative_unicode() {
        let cwd = Path::default();
        assert_eq!(
            cwd.resolve(r"..\Resources/a").unwrap().relative(),
            "Resources/a"
        );
        assert_eq!(cwd.resolve(r"c:\Program").unwrap(), cwd);
        let temp = cwd.resolve(r"%tEmP%\تست\文").unwrap();
        assert_eq!(temp.root(), Root::Temp);
        assert_eq!(temp.relative(), "تست/文");
        assert_eq!(temp.resolve(r"\a").unwrap().relative(), "a");
        assert_eq!(temp.resolve("%APPDATA%/a").unwrap().root(), Root::Data);
        assert_eq!(cwd.resolve("%USERPROFILE%/a").unwrap().root(), Root::Home);
    }
    #[test]
    fn reject_ambiguous_names_and_escape() {
        for name in [
            r"..\..\x",
            r"T:\..",
            r"\\server\share",
            r"C:relative",
            r"\\?\C:\",
            r"Z:\a",
            "a:b",
            "CON.txt",
            "nul",
            "x. ",
            "%PATH%",
            "LPT9",
            "x\0y",
        ] {
            assert!(Path::default().resolve(name).is_err(), "{name}");
        }
    }
}
