use core::convert::Infallible;
use core::fmt;
use core::str::FromStr;

/// Supported syntax highlighting languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum Language {
    Bash = 1,
    Css = 2,
    Diff = 3,
    Html = 4,
    JavaScript = 5,
    Json = 6,
    Jsx = 7,
    Markdown = 8,
    Python = 9,
    Rust = 10,
    Sql = 11,
    Toml = 12,
    Tsx = 13,
    TypeScript = 14,
    Yaml = 15,
    Ansi = 16,
    #[default]
    Plain = 0,
}

impl Language {
    /// Parses a language identifier or alias case-insensitively.
    ///
    /// Unknown or empty identifiers fall back to [`Language::Plain`].
    pub fn parse(name: &str) -> Self {
        Self::try_parse(name).unwrap_or(Self::Plain)
    }

    /// Parses a recognized language identifier or alias case-insensitively.
    ///
    /// Returns `None` for empty or unrecognized identifiers.
    pub fn try_parse(name: &str) -> Option<Self> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }

        if trimmed.eq_ignore_ascii_case("bash")
            || trimmed.eq_ignore_ascii_case("sh")
            || trimmed.eq_ignore_ascii_case("shell")
            || trimmed.eq_ignore_ascii_case("shellscript")
            || trimmed.eq_ignore_ascii_case("zsh")
        {
            Some(Self::Bash)
        } else if trimmed.eq_ignore_ascii_case("css") {
            Some(Self::Css)
        } else if trimmed.eq_ignore_ascii_case("diff") || trimmed.eq_ignore_ascii_case("patch") {
            Some(Self::Diff)
        } else if trimmed.eq_ignore_ascii_case("html") {
            Some(Self::Html)
        } else if trimmed.eq_ignore_ascii_case("javascript") || trimmed.eq_ignore_ascii_case("js") {
            Some(Self::JavaScript)
        } else if trimmed.eq_ignore_ascii_case("json") || trimmed.eq_ignore_ascii_case("jsonc") {
            Some(Self::Json)
        } else if trimmed.eq_ignore_ascii_case("jsx") {
            Some(Self::Jsx)
        } else if trimmed.eq_ignore_ascii_case("markdown") || trimmed.eq_ignore_ascii_case("md") {
            Some(Self::Markdown)
        } else if trimmed.eq_ignore_ascii_case("python") || trimmed.eq_ignore_ascii_case("py") {
            Some(Self::Python)
        } else if trimmed.eq_ignore_ascii_case("rust") || trimmed.eq_ignore_ascii_case("rs") {
            Some(Self::Rust)
        } else if trimmed.eq_ignore_ascii_case("sql") {
            Some(Self::Sql)
        } else if trimmed.eq_ignore_ascii_case("toml") {
            Some(Self::Toml)
        } else if trimmed.eq_ignore_ascii_case("tsx") {
            Some(Self::Tsx)
        } else if trimmed.eq_ignore_ascii_case("typescript") || trimmed.eq_ignore_ascii_case("ts") {
            Some(Self::TypeScript)
        } else if trimmed.eq_ignore_ascii_case("yaml") || trimmed.eq_ignore_ascii_case("yml") {
            Some(Self::Yaml)
        } else if trimmed.eq_ignore_ascii_case("ansi") {
            Some(Self::Ansi)
        } else if trimmed.eq_ignore_ascii_case("plain")
            || trimmed.eq_ignore_ascii_case("text")
            || trimmed.eq_ignore_ascii_case("txt")
        {
            Some(Self::Plain)
        } else {
            None
        }
    }

    /// Returns the canonical lowercase name of the language.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bash => "bash",
            Self::Css => "css",
            Self::Diff => "diff",
            Self::Html => "html",
            Self::JavaScript => "javascript",
            Self::Json => "json",
            Self::Jsx => "jsx",
            Self::Markdown => "markdown",
            Self::Python => "python",
            Self::Rust => "rust",
            Self::Sql => "sql",
            Self::Toml => "toml",
            Self::Tsx => "tsx",
            Self::TypeScript => "typescript",
            Self::Yaml => "yaml",
            Self::Ansi => "ansi",
            Self::Plain => "plain",
        }
    }

    /// Encodes this language into a compact `u8` tag for [`crate::LineState`].
    pub(crate) const fn to_tag(self) -> u8 {
        self as u8
    }

    /// Decodes a compact `u8` tag produced by [`Self::to_tag`].
    pub(crate) const fn from_tag(tag: u8) -> Self {
        match tag {
            1 => Self::Bash,
            2 => Self::Css,
            3 => Self::Diff,
            4 => Self::Html,
            5 => Self::JavaScript,
            6 => Self::Json,
            7 => Self::Jsx,
            8 => Self::Markdown,
            9 => Self::Python,
            10 => Self::Rust,
            11 => Self::Sql,
            12 => Self::Toml,
            13 => Self::Tsx,
            14 => Self::TypeScript,
            15 => Self::Yaml,
            16 => Self::Ansi,
            _ => Self::Plain,
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Language {
    type Err = Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::parse(s))
    }
}
