//! Editor-only colors. Source palettes and licenses are listed in docs/ui.
use crate::{Color, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorScheme {
    pub name: &'static str,
    pub background: Color,
    pub foreground: Color,
    pub keyword: Color,
    pub string: Color,
    pub number: Color,
    pub comment: Color,
    pub ty: Color,
    pub function: Color,
    pub variable: Color,
    pub constant: Color,
    pub operator: Color,
    pub punctuation: Color,
    pub gutter: Color,
    pub line_number: Color,
    pub current_line: Color,
    pub cursor: Color,
    pub selection: Color,
    pub search: Color,
    pub search_current: Color,
    pub diagnostic: Color,
    pub addition: Color,
    pub deletion: Color,
}

impl EditorScheme {
    pub fn follow(theme: &Theme) -> Self {
        SCHEMES[usize::from(!theme.is_light())]
    }

    /// Keep window, menus and other controls on the caller's theme.
    pub fn surface(&self, theme: &Theme) -> Theme {
        let mut t = theme.clone();
        t.bg = self.background;
        t.text = self.foreground;
        t.panel_alt = self.gutter;
        t.text_dim = self.line_number;
        t.border = self.background.mix(self.foreground, 36);
        t.chrome.selection = self.selection;
        t
    }
}

// Background, foreground, keyword, string, number, comment, type, function, error, accent.
const fn scheme(name: &'static str, rgb: [u32; 10]) -> EditorScheme {
    let mut colors = [Color::TRANSPARENT; 10];
    let mut i = 0;
    while i < 10 {
        colors[i] = Color(0xff000000 | rgb[i]);
        i += 1;
    }
    let [bg, fg, keyword, string, number, comment, ty, function, error, accent] = colors;
    EditorScheme {
        name,
        background: bg,
        foreground: fg,
        keyword,
        string,
        number,
        comment,
        ty,
        function,
        variable: ty.mix(fg, 64),
        constant: number,
        operator: keyword,
        punctuation: fg.mix(comment, 76),
        gutter: bg.mix(fg, 12),
        line_number: comment.mix(fg, 45),
        current_line: bg.mix(fg, 18),
        cursor: fg,
        selection: bg.mix(accent, 75),
        search: function,
        search_current: accent,
        diagnostic: error,
        addition: string,
        deletion: error,
    }
}

// Stable order for the version-one account preference.
#[rustfmt::skip]
pub static SCHEMES: [EditorScheme;12]=[
    scheme("Sunlight Light",   [0xf2f2f5,0x111111,0x994400,0x246e3e,0x853e99,0x666677,0x02666c,0x2454a0,0xb71c1c,0xe68a00]),
    scheme("Sunlight Dark",    [0x121214,0xf0f0f0,0xffbf40,0x92d69b,0xd3a8ff,0x9999aa,0x79d9cc,0x91c5ff,0xff8a80,0xffa500]),
    scheme("Dracula",          [0x282a36,0xf8f8f2,0xff79c6,0xf1fa8c,0xbd93f9,0x6272a4,0x8be9fd,0x50fa7b,0xff5555,0xffb86c]),
    scheme("Nord",             [0x2e3440,0xd8dee9,0x81a1c1,0xa3be8c,0xb48ead,0x7b88a1,0x8fbcbb,0x88c0d0,0xbf616a,0xebcb8b]),
    scheme("Catppuccin Latte", [0xeff1f5,0x4c4f69,0x8839ef,0x40a02b,0xfe640b,0x6c6f85,0x179299,0x1e66f5,0xd20f39,0xdf8e1d]),
    scheme("Catppuccin Mocha", [0x1e1e2e,0xcdd6f4,0xcba6f7,0xa6e3a1,0xfab387,0x9399b2,0x94e2d5,0x89b4fa,0xf38ba8,0xf9e2af]),
    scheme("Gruvbox Light",    [0xfbf1c7,0x3c3836,0x9d0006,0x79740e,0x8f3f71,0x7c6f64,0x427b58,0x076678,0x9d0006,0xd79921]),
    scheme("Gruvbox Dark",     [0x282828,0xebdbb2,0xfb4934,0xb8bb26,0xd3869b,0xa89984,0x8ec07c,0x83a598,0xfb4934,0xfabd2f]),
    scheme("Solarized Light",  [0xfdf6e3,0x657b83,0x859900,0x2aa198,0xd33682,0x839496,0xb58900,0x268bd2,0xdc322f,0xcb4b16]),
    scheme("Solarized Dark",   [0x002b36,0x839496,0x859900,0x2aa198,0xd33682,0x657b83,0xb58900,0x268bd2,0xdc322f,0xcb4b16]),
    scheme("Tokyo Night",      [0x1a1b26,0xc0caf5,0xbb9af7,0x9ece6a,0xff9e64,0x565f89,0x2ac3de,0x7aa2f7,0xf7768e,0xe0af68]),
    scheme("One Dark",         [0x282c34,0xabb2bf,0xc678dd,0x98c379,0xd19a66,0x5c6370,0xe5c07b,0x61afef,0xe06c75,0xe5c07b]),
];
