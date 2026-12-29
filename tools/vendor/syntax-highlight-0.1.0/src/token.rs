use alloc::string::{String, ToString};

use crate::ansi::AnsiStyle;

/// Semantic token category produced by a syntax highlighter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TokenKind {
    #[default]
    Plain,
    Keyword,
    Type,
    String,
    Comment,
    Function,
    Macro,
    Number,
    Attribute,
    Operator,
    Punctuation,
    DiffAdd,
    DiffDel,
    Ansi(AnsiStyle),
}

impl TokenKind {
    /// Returns the `.hl-*` CSS class name (without leading dot) for this token kind,
    /// or `None` when the token uses default foreground styling or inline ANSI styles.
    pub const fn css_class(self) -> Option<&'static str> {
        match self {
            Self::Keyword => Some("hl-kw"),
            Self::Type => Some("hl-ty"),
            Self::String => Some("hl-str"),
            Self::Comment => Some("hl-cm"),
            Self::Function => Some("hl-fn"),
            Self::Macro => Some("hl-mac"),
            Self::Number => Some("hl-num"),
            Self::Attribute => Some("hl-attr"),
            Self::DiffAdd => Some("hl-diff-add"),
            Self::DiffDel => Some("hl-diff-del"),
            Self::Plain | Self::Operator | Self::Punctuation | Self::Ansi(_) => None,
        }
    }
}

/// Borrowed syntax-highlighted text slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StyledSpan<'a> {
    pub text: &'a str,
    pub kind: TokenKind,
}

impl<'a> StyledSpan<'a> {
    /// Creates a new borrowed [`StyledSpan`].
    pub const fn new(text: &'a str, kind: TokenKind) -> Self {
        Self { text, kind }
    }

    /// Converts this borrowed span into an [`OwnedSpan`].
    pub fn to_owned_span(self) -> OwnedSpan {
        OwnedSpan {
            text: self.text.to_string(),
            kind: self.kind,
        }
    }
}

/// Owned syntax-highlighted text span suitable for caching across reactive renders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedSpan {
    pub text: String,
    pub kind: TokenKind,
}

impl OwnedSpan {
    /// Creates a new [`OwnedSpan`].
    pub fn new(text: impl Into<String>, kind: TokenKind) -> Self {
        Self {
            text: text.into(),
            kind,
        }
    }

    /// Borrows this span as a [`StyledSpan`].
    pub fn as_styled(&self) -> StyledSpan<'_> {
        StyledSpan {
            text: &self.text,
            kind: self.kind,
        }
    }
}

impl From<StyledSpan<'_>> for OwnedSpan {
    fn from(span: StyledSpan<'_>) -> Self {
        span.to_owned_span()
    }
}

/// Compact multi-line lexer state threaded between consecutive lines.
///
/// `LineState::INITIAL` (`LineState(0)`) represents neutral top-level state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LineState(pub u32);

impl LineState {
    /// Initial top-level state with no open multi-line constructs.
    pub const INITIAL: Self = Self(0);

    /// Returns `true` when no multi-line construct is currently open.
    pub const fn is_initial(self) -> bool {
        self.0 == 0
    }
}
