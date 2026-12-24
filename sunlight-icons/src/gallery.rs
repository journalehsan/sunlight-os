use super::*;
use core::fmt;

#[derive(Clone, Copy)]
pub enum Preview {
    Glyph(Symbol),
    Color(&'static ColorIcon),
}

pub fn catalog<'a>(
    category: Option<&'a str>,
    query: &'a str,
    size: u32,
) -> impl Iterator<Item = Preview> + 'a {
    SYMBOLS
        .iter()
        .map(|entry| Preview::Glyph(entry.symbol))
        .chain(COLORS.iter().map(Preview::Color))
        .filter(move |item| {
            category.is_none_or(|group| group == item.category())
                && item.matches(query)
                && item.bytes(size).is_some()
        })
}

impl Preview {
    pub fn name(self) -> &'static str {
        match self {
            Self::Glyph(symbol) => symbol.entry().id,
            Self::Color(icon) => icon.name,
        }
    }
    pub fn category(self) -> &'static str {
        match self {
            Self::Glyph(symbol) => symbol.entry().category,
            Self::Color(icon) => icon.category,
        }
    }
    pub fn source(self) -> (&'static str, &'static str) {
        match self {
            Self::Glyph(Symbol::SaveAs) => ("extensions/save-as.svg", "SunlightOS / MIT"),
            Self::Glyph(symbol) => (symbol.entry().tabler, "Tabler 3.34.1 / MIT"),
            Self::Color(icon) => (icon.path, "Modern Office Night / GPL-3.0"),
        }
    }
    pub fn matches(self, query: &str) -> bool {
        let contains = |value: &str| {
            query.is_empty()
                || value
                    .as_bytes()
                    .windows(query.len())
                    .any(|part| part.eq_ignore_ascii_case(query.as_bytes()))
        };
        contains(self.name())
            || match self {
                Self::Glyph(symbol) => {
                    contains(symbol.entry().tabler) || contains(symbol.entry().material)
                }
                Self::Color(icon) => contains(icon.alias),
            }
    }
    pub fn bytes(self, size: u32) -> Option<usize> {
        Some(
            match self {
                Self::Glyph(symbol) => symbol.mask(Provider::Tabler, size)?,
                Self::Color(icon) => icon.rgba(size)?,
            }
            .len(),
        )
    }
    pub fn monitor(self, size: u32) -> bool {
        match self {
            Self::Glyph(symbol) => MONITOR.contains(&(symbol, size)),
            Self::Color(icon) => size == 24 && (icon.monitor || icon.alias == "file"),
        }
    }
    pub fn render(self, canvas: &mut Canvas, rect: Rect, ink: Color) -> bool {
        match self {
            Self::Glyph(symbol) => symbol.draw(canvas, Provider::Tabler, rect, ink),
            Self::Color(icon) => icon.draw(canvas, rect),
        }
    }
    pub fn example(self, out: &mut impl fmt::Write) -> fmt::Result {
        match self {
            Self::Glyph(symbol) => write!(
                out,
                "Symbol::{symbol:?}.draw(canvas, Provider::Tabler, rect, ink)"
            ),
            Self::Color(icon) => write!(
                out,
                "ColorIcon::lookup({:?}, {:?}).unwrap().draw(canvas, rect)",
                icon.category, icon.name
            ),
        }
    }
}
