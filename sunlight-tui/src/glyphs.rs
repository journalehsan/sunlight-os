#[derive(Clone, Copy)]
pub enum Glyph {
    TreeFork,
    TreeEnd,
    TreeStem,
    Rule,
    Marker,
    Bar,
    Separator,
    Ellipsis,
}
impl Glyph {
    pub const fn get(self, unicode: bool) -> &'static str {
        let pair = match self {
            Self::TreeFork => ("├── ", "|-- "),
            Self::TreeEnd => ("└── ", "`-- "),
            Self::TreeStem => ("│   ", "|   "),
            Self::Rule => ("─", "-"),
            Self::Marker => ("█", ">"),
            Self::Bar => ("▌", "#"),
            Self::Separator => ("›", ">"),
            Self::Ellipsis => ("…", "..."),
        };
        if unicode {
            pair.0
        } else {
            pair.1
        }
    }
}
