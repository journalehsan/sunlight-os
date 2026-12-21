macro_rules! registry {
    ($($name:ident => ($ascii:literal, $glyph:literal)),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon { $($name),+ }

        impl Icon {
            pub const ALL: &'static [(Self, &'static str)] = &[$((Self::$name, stringify!($name))),+];
            pub const fn ascii(self) -> &'static str {
                match self { $(Self::$name => $ascii),+ }
            }
        }
        impl SymbolProfile for MaterialV1 {
            fn symbol(&self, icon: Icon) -> Option<Symbol> {
                Some(Symbol { glyph: match icon { $(Icon::$name => $glyph),+ }, columns: Columns::One })
            }
        }
    }
}

pub struct MaterialV1;

registry! {
    Sunlight => ("*", '\u{e430}'),
    Computer => ("pc", '\u{e30a}'),
    Cpu => ("cp", '\u{e30d}'),
    Memory => ("me", '\u{e322}'),
    Storage => ("st", '\u{e1db}'),
    Network => ("ne", '\u{e63e}'),
    Display => ("ds", '\u{e30b}'),
    Battery => ("bt", '\u{e1a4}'),
    Temperature => ("tm", '\u{e80e}'),
    Clock => ("@", '\u{e8b5}'),
    User => ("u", '\u{e7fd}'),
    Administrator => ("#", '\u{e8e8}'),
    Terminal => (">", '\u{e86f}'),
    Settings => ("se", '\u{e8b8}'),
    Folder => ("d", '\u{e2c7}'),
    OpenFolder => ("D", '\u{e2c8}'),
    Home => ("~", '\u{e88a}'),
    Root => ("/", '\u{e2c9}'),
    File => ("f", '\u{e24d}'),
    HiddenFile => (".", '\u{e8f5}'),
    Executable => ("x", '\u{e037}'),
    Link => ("l", '\u{e157}'),
    Archive => ("z", '\u{e149}'),
    Device => ("dv", '\u{e1e0}'),
    Pipe => ("|", '\u{e8d4}'),
    Socket => ("so", '\u{e335}'),
    Rust => ("rs", '\u{e869}'),
    C => ("C", '\u{e86f}'),
    Cpp => ("C+", '\u{e86f}'),
    Python => ("py", '\u{e86f}'),
    JavaScript => ("js", '\u{e86f}'),
    TypeScript => ("ts", '\u{e86f}'),
    Html => ("ht", '\u{e894}'),
    Css => ("cs", '\u{e3ae}'),
    Shell => ("sh", '\u{e86f}'),
    Git => ("gi", '\u{e80d}'),
    Json => ("{}", '\u{e8b8}'),
    Toml => ("to", '\u{e8b8}'),
    Yaml => ("ya", '\u{e8b8}'),
    Markdown => ("md", '\u{e242}'),
    Makefile => ("mk", '\u{e869}'),
    Cargo => ("ca", '\u{e8f6}'),
    Image => ("im", '\u{e3f4}'),
    Audio => ("au", '\u{e405}'),
    Video => ("vi", '\u{e04b}'),
    Pdf => ("pd", '\u{e415}'),
    Document => ("do", '\u{e873}'),
    Font => ("ft", '\u{e167}'),
    Spreadsheet => ("xl", '\u{e8f0}'),
    Presentation => ("pp", '\u{e41b}'),
    NativeElf => ("el", '\u{e30a}'),
    SunApp => ("sa", '\u{e5c3}'),
    Service => ("sv", '\u{e8b9}'),
    Configuration => ("cf", '\u{e429}'),
    Theme => ("th", '\u{e40a}'),
    Wallpaper => ("wp", '\u{e1bc}'),
    Success => ("+", '\u{e5ca}'),
    Warning => ("!", '\u{e8b2}'),
    Error => ("X", '\u{e160}'),
    Information => ("i", '\u{e88e}'),
    Lock => ("L", '\u{e897}'),
    Unlock => ("U", '\u{e898}'),
    Download => ("dn", '\u{e2c4}'),
    Upload => ("up", '\u{e2c6}'),
    Branch => ("br", '\u{e80d}'),
    DirectorySeparator => ("/", '\u{e5cc}'),
    Prompt => (">", '\u{e315}'),
    PowerlineRight => (">", '\u{e0b0}'),
    PowerlineLeft => ("<", '\u{e0b2}'),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum IconMode {
    #[default]
    Auto,
    Always,
    Never,
}

impl IconMode {
    pub fn parse(arg: &str) -> Option<Self> {
        match arg {
            "--icons=auto" => Some(Self::Auto),
            "--icons=always" => Some(Self::Always),
            "--icons=never" => Some(Self::Never),
            _ => None,
        }
    }

    pub fn resolve(
        self,
        tty: bool,
        term: Option<&str>,
        profile: Option<&str>,
    ) -> Option<MaterialV1> {
        (tty && match self {
            Self::Auto => term != Some("dumb") && profile == Some("material-v1"),
            Self::Always => true,
            Self::Never => false,
        })
        .then_some(MaterialV1)
    }

    #[cfg(feature = "native")]
    pub fn detect(self, fd: i32) -> Option<MaterialV1> {
        use sunlight_libc::env::getenv;
        self.resolve(
            crate::is_terminal(fd),
            getenv(b"TERM"),
            getenv(b"SUNLIGHT_SYMBOLS"),
        )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_requires_a_terminal_and_auto_requires_the_profile() {
        let profile = Some("material-v1");
        for mode in [IconMode::Always, IconMode::Auto, IconMode::Never] {
            assert!(mode.resolve(false, None, profile).is_none());
        }
        assert!(IconMode::Auto
            .resolve(true, Some("xterm-256color"), None)
            .is_none());
        assert!(IconMode::Auto
            .resolve(true, Some("dumb"), profile)
            .is_none());
        assert!(IconMode::Auto.resolve(true, None, profile).is_some());
        assert!(IconMode::Never.resolve(true, None, profile).is_none());
        assert!(IconMode::Always.resolve(true, None, None).is_some());
        assert_eq!(IconMode::parse("--icons=automatic"), None);
    }

    #[test]
    fn semantic_marks_have_one_cell_and_safe_fallbacks() {
        use unicode_width::UnicodeWidthChar;
        for &(icon, _) in Icon::ALL {
            assert_eq!(MaterialV1.symbol(icon).unwrap().glyph.width(), Some(1));
            assert!(
                !icon.ascii().is_empty()
                    && icon.ascii().bytes().all(|byte| byte.is_ascii_graphic())
            );
        }
    }
}
