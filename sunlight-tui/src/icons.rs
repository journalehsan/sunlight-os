//! Terminal presentation policy. Supplementary assignments belong to a
//! renderer profile; command output should use its plain labels when redirected.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Sunlight,
    Folder,
    File,
    Executable,
    Archive,
    Image,
    Audio,
    Video,
    Document,
    Rust,
    Python,
    C,
    Cpp,
    Git,
    Network,
    Storage,
    Cpu,
    Memory,
    Terminal,
    User,
    Administrator,
    Success,
    Warning,
    Error,
    Clock,
    PowerlineLeft,
    PowerlineRight,
}

impl Icon {
    pub const fn ascii(self) -> &'static str {
        match self {
            Self::Sunlight => "*",
            Self::Folder => "d",
            Self::File => "f",
            Self::Executable => "x",
            Self::Archive => "z",
            Self::Image => "im",
            Self::Audio => "au",
            Self::Video => "vi",
            Self::Document => "do",
            Self::Rust => "rs",
            Self::Python => "py",
            Self::C => "C",
            Self::Cpp => "C+",
            Self::Git => "gi",
            Self::Network => "ne",
            Self::Storage => "st",
            Self::Cpu => "cp",
            Self::Memory => "me",
            Self::Terminal => ">",
            Self::User => "u",
            Self::Administrator => "#",
            Self::Success => "+",
            Self::Warning => "!",
            Self::Error => "X",
            Self::Clock => "@",
            Self::PowerlineLeft => "<",
            Self::PowerlineRight => ">",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Columns {
    One,
    Two,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub glyph: char,
    pub columns: Columns,
}

pub trait SymbolProfile {
    fn symbol(&self, icon: Icon) -> Option<Symbol>;
}
