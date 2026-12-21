use crate::{icons::Icon, theme::Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Directory,
    Link,
    Executable,
    File,
}

pub fn classify(kind: Kind, name: &str) -> (Role, Icon) {
    match kind {
        Kind::Directory => {
            return (
                Role::Directory,
                match name {
                    "/" => Icon::Root,
                    "home" | "~" => Icon::Home,
                    ".git" => Icon::Git,
                    "Downloads" => Icon::Download,
                    _ => Icon::Folder,
                },
            )
        }
        Kind::Link => return (Role::Link, Icon::Link),
        Kind::Executable => return (Role::Executable, Icon::Executable),
        Kind::File => {}
    }
    for (special, role, icon) in [
        ("Cargo.toml", Role::Accent, Icon::Cargo),
        ("Cargo.lock", Role::Accent, Icon::Cargo),
        ("Makefile", Role::Source, Icon::Makefile),
        (".git", Role::Accent, Icon::Git),
        (".gitignore", Role::Accent, Icon::Git),
        ("README", Role::Primary, Icon::Document),
        ("LICENSE", Role::Primary, Icon::Document),
    ] {
        if name.eq_ignore_ascii_case(special) {
            return (role, icon);
        }
    }
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    let is = |values: &[&str]| values.iter().any(|value| ext.eq_ignore_ascii_case(value));
    if is(&["elf"]) {
        (Role::Executable, Icon::NativeElf)
    } else if is(&["sunapp"]) {
        (Role::Executable, Icon::SunApp)
    } else if is(&["tar", "gz", "bz2", "xz", "zip", "7z", "rar", "zst", "tgz"]) {
        (Role::Archive, Icon::Archive)
    } else if is(&[
        "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "tga", "ico",
    ]) {
        (Role::Media, Icon::Image)
    } else if is(&["mp3", "wav", "flac", "ogg", "m4a", "opus"]) {
        (Role::Audio, Icon::Audio)
    } else if is(&["mp4", "webm", "avi", "mov", "mkv"]) {
        (Role::Video, Icon::Video)
    } else if is(&["rs"]) {
        (Role::Source, Icon::Rust)
    } else if is(&[
        "sh", "bash", "py", "js", "ts", "c", "cpp", "cc", "cxx", "hpp", "h", "go", "lua",
    ]) {
        let icon = if is(&["sh", "bash"]) {
            Icon::Shell
        } else if is(&["py"]) {
            Icon::Python
        } else if is(&["js"]) {
            Icon::JavaScript
        } else if is(&["ts"]) {
            Icon::TypeScript
        } else if is(&["c", "h"]) {
            Icon::C
        } else if is(&["cpp", "cc", "cxx", "hpp"]) {
            Icon::Cpp
        } else {
            Icon::File
        };
        (Role::Source, icon)
    } else if is(&["json"]) {
        (Role::Accent, Icon::Json)
    } else if is(&["toml"]) {
        (Role::Accent, Icon::Toml)
    } else if is(&["yaml", "yml"]) {
        (Role::Accent, Icon::Yaml)
    } else if is(&["ini", "conf", "cfg", "xml"]) {
        (Role::Accent, Icon::Configuration)
    } else if is(&["html", "htm"]) {
        (Role::Source, Icon::Html)
    } else if is(&["css"]) {
        (Role::Source, Icon::Css)
    } else if is(&["pdf"]) {
        (Role::Primary, Icon::Pdf)
    } else if is(&["ttf", "otf", "woff", "woff2"]) {
        (Role::Primary, Icon::Font)
    } else if is(&["md", "markdown"]) {
        (Role::Primary, Icon::Markdown)
    } else if is(&["csv", "xls", "xlsx", "ods"]) {
        (Role::Primary, Icon::Spreadsheet)
    } else if is(&["ppt", "pptx", "odp"]) {
        (Role::Primary, Icon::Presentation)
    } else if is(&["service"]) {
        (Role::Accent, Icon::Service)
    } else if is(&["theme"]) {
        (Role::Accent, Icon::Theme)
    } else if is(&["txt", "doc", "docx", "odt"]) {
        (Role::Primary, Icon::Document)
    } else if name.starts_with('.') {
        (Role::Primary, Icon::HiddenFile)
    } else {
        (Role::Primary, Icon::File)
    }
}

#[derive(Clone, Copy)]
pub struct Marks(bool);

impl Marks {
    pub fn resolve(
        mode: crate::icons::IconMode,
        terminal: bool,
        term: Option<&str>,
        profile: Option<&str>,
    ) -> Self {
        Self(mode.resolve(terminal, term, profile).is_some())
    }

    pub fn width(self) -> usize {
        if self.0 {
            2
        } else {
            0
        }
    }

    pub fn label(
        self,
        output: crate::output::Output,
        kind: Kind,
        name: &str,
        display: impl core::fmt::Display,
        writer: &mut impl core::fmt::Write,
    ) -> core::fmt::Result {
        use crate::icons::{MaterialV1, SymbolProfile};
        let (role, icon) = classify(kind, name);
        if self.0 {
            if let Some(symbol) = MaterialV1.symbol(icon) {
                return write!(
                    writer,
                    "{}",
                    output.style(role, format_args!("{} {}", symbol.glyph, display))
                );
            }
        }
        write!(writer, "{}", output.style(role, display))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_wins_over_name_hints() {
        for (name, icon) in [
            ("Cargo.toml", Icon::Cargo),
            ("Cargo.lock", Icon::Cargo),
            ("Makefile", Icon::Makefile),
            ("README", Icon::Document),
            ("LICENSE", Icon::Document),
            (".gitignore", Icon::Git),
            ("app.SunApp", Icon::SunApp),
            ("app.ELF", Icon::NativeElf),
            ("notes.PDF", Icon::Pdf),
            ("font.otf", Icon::Font),
        ] {
            assert_eq!(classify(Kind::File, name).1, icon);
            assert_eq!(classify(Kind::Link, name).1, Icon::Link);
            assert_eq!(classify(Kind::Executable, name).1, Icon::Executable);
            assert_eq!(classify(Kind::Directory, name).1, Icon::Folder);
        }
        assert_eq!(classify(Kind::Directory, ".git").1, Icon::Git);
    }
}
