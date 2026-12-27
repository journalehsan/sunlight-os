#![no_std]
pub mod gallery;
use sunlight_ui::{Canvas, Color, Rect, UiSymbol};
#[cfg(feature = "viewer")]
pub mod viewer;
include!(concat!(env!("OUT_DIR"), "/catalog.rs"));
pub static ATLAS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/atlas.bin"));
#[used]
static ICON_CREDITS: &str = NOTICES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Regular,
    Outlined,
    Tabler,
    Native,
}
pub const PROVIDERS: [Provider; 4] = [
    Provider::Regular,
    Provider::Outlined,
    Provider::Tabler,
    Provider::Native,
];
impl Provider {
    pub fn name(self) -> &'static str {
        [
            "Material Icons",
            "Symbols Outlined",
            "Tabler Outline",
            "UiSymbol",
        ][self as usize]
    }
}
pub struct Entry {
    pub symbol: Symbol,
    pub id: &'static str,
    pub category: &'static str,
    pub material: &'static str,
    pub tabler: &'static str,
    codes: [u32; 2],
}
pub struct ColorIcon {
    pub category: &'static str,
    pub name: &'static str,
    pub path: &'static str,
    pub alias: &'static str,
    starts: [usize; 8],
    pub monitor: bool,
}
pub const NOTICES: &str = concat!(
    include_str!("../tabler/LICENSE"),
    "\n",
    include_str!("../../docs/icons/SunlightOS/README.md"),
    "\n",
    include_str!("../../docs/icons/SunlightOS/AUTHORS")
);
fn paint(canvas: &mut Canvas, rect: Rect, data: &[u8], tint: Option<Color>) {
    let stride = if tint.is_some() { 1 } else { 4 };
    for (index, pixel) in data.chunks_exact(stride).enumerate() {
        let color = if let Some(ink) = tint {
            Color::rgba(
                ink.r(),
                ink.g(),
                ink.b(),
                ((ink.a() as u16 * pixel[0] as u16 + 127) / 255) as u8,
            )
        } else {
            Color::rgba(pixel[0], pixel[1], pixel[2], pixel[3])
        };
        if color.a() != 0 {
            canvas.blend_pixel(
                rect.x + (index as u32 % rect.w) as i32,
                rect.y + (index as u32 / rect.w) as i32,
                color,
            );
        }
    }
}
impl ColorIcon {
    pub fn rgba(&self, size: u32) -> Option<&'static [u8]> {
        let start = self.starts[SIZES.iter().position(|side| *side == size)?];
        ATLAS.get(start..start.checked_add((size * size * 4) as usize)?)
    }
    pub fn lookup(category: &str, name: &str) -> Option<&'static Self> {
        COLORS.iter().find(|icon| {
            icon.category == category
                && !name.is_empty()
                && (icon.name == name || icon.alias == name)
        })
    }
    pub fn resolve(category: &str, name: &str) -> (&'static Self, bool) {
        if let Some(icon) = Self::lookup(category, name) {
            return (icon, false);
        }
        (
            Self::lookup("MIME", "application-octet-stream").unwrap(),
            true,
        )
    }
    pub fn draw(&self, canvas: &mut Canvas, rect: Rect) -> bool {
        if let Some(data) = self.rgba(rect.w).filter(|_| rect.w == rect.h) {
            paint(canvas, rect, data, None);
            true
        } else {
            missing(canvas, rect, Color::rgb(230, 100, 60));
            false
        }
    }
}
fn missing(canvas: &mut Canvas, rect: Rect, ink: Color) {
    canvas.stroke_rounded_rect(rect, 2, 1, ink);
    canvas.draw_ui_symbol_centered(rect, UiSymbol::Help, ink);
}
impl Symbol {
    pub fn entry(self) -> &'static Entry {
        &SYMBOLS[self as usize]
    }
    pub fn lookup(id: &str) -> Option<Self> {
        SYMBOLS
            .iter()
            .find(|entry| entry.id.eq_ignore_ascii_case(id))
            .map(|entry| entry.symbol)
    }
    pub fn code(self, provider: Provider) -> Option<u32> {
        self.entry()
            .codes
            .get(provider as usize)
            .copied()
            .filter(|code| *code != 0)
    }
    pub fn mask(self, provider: Provider, size: u32) -> Option<&'static [u8]> {
        let start = offset(self, provider, size)?;
        ATLAS.get(start..start + (size * size) as usize)
    }
    pub fn native(self) -> Option<UiSymbol> {
        Some(match self {
            Self::Home => UiSymbol::Home,
            Self::Search => UiSymbol::Search,
            Self::Back => UiSymbol::Back,
            Self::Forward => UiSymbol::Forward,
            Self::Up => UiSymbol::Up,
            Self::More => UiSymbol::MoreHorizontal,
            Self::Folder => UiSymbol::Folder,
            Self::File => UiSymbol::File,
            Self::Close => UiSymbol::Close,
            Self::Network => UiSymbol::Network,
            Self::Volume => UiSymbol::Volume,
            Self::Play => UiSymbol::Play,
            Self::Pause => UiSymbol::Pause,
            Self::Stop => UiSymbol::Stop,
            Self::NextTrack => UiSymbol::NextTrack,
            Self::PreviousTrack => UiSymbol::PreviousTrack,
            Self::Minimize => UiSymbol::Minimize,
            Self::Maximize => UiSymbol::Maximize,
            Self::RestoreWindow => UiSymbol::Restore,
            Self::Pin => UiSymbol::Pin,
            Self::Help => UiSymbol::Help,
            _ => return None,
        })
    }
    pub fn draw(self, canvas: &mut Canvas, provider: Provider, rect: Rect, ink: Color) -> bool {
        if let Some(native) = self.native().filter(|_| provider == Provider::Native) {
            canvas.draw_ui_symbol_centered(rect, native, ink);
            true
        } else if let Some(alpha) = self.mask(provider, rect.w).filter(|_| rect.w == rect.h) {
            paint(canvas, rect, alpha, Some(ink));
            true
        } else {
            missing(canvas, rect, ink);
            false
        }
    }
}
#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    fn test_symbol() -> Symbol {
        if cfg!(feature = "files") {
            Symbol::Grid
        } else {
            Symbol::Pause
        }
    }
    #[test]
    fn declared_pairs_and_provider_isolation() {
        if cfg!(feature = "files") {
            for (category, key) in [
                ("Places", "home"),
                ("MIME", "application/pdf"),
                ("Devices", "usb"),
            ] {
                let icon = ColorIcon::lookup(category, key).unwrap();
                for size in [24, 48] {
                    assert!(icon
                        .rgba(size)
                        .unwrap()
                        .chunks_exact(4)
                        .any(|pixel| pixel[3] > 0));
                }
            }
        }
        for &(symbol, size) in MONITOR {
            let mask = symbol.mask(Provider::Tabler, size).unwrap();
            assert_eq!(mask.len(), (size * size) as usize);
            assert!(mask.iter().any(|value| *value > 0));
            assert!(core::ptr::eq(
                mask,
                symbol.mask(Provider::Tabler, size).unwrap()
            ));
        }
        assert!(Symbol::lookup("invalid-id").is_none());
        assert!(Symbol::Search.mask(Provider::Tabler, 17).is_none());
        assert!(ColorIcon::lookup("Applications", "plasma-browser-integration").is_none());
        assert!(ColorIcon::resolve("Applications", "broken").1);
        if !cfg!(feature = "viewer") {
            for entry in SYMBOLS {
                for size in SIZES {
                    for provider in [Provider::Regular, Provider::Outlined] {
                        assert!(entry.symbol.mask(provider, size).is_none());
                    }
                    assert_eq!(
                        entry.symbol.mask(Provider::Tabler, size).is_some(),
                        MONITOR.contains(&(entry.symbol, size))
                            || cfg!(feature = "gallery") && size == 24
                    );
                }
            }
            if !cfg!(feature = "gallery") {
                let base = if cfg!(feature = "files") { 320 } else { 40 } * 1024;
                let owl = if cfg!(feature = "wiseowl") {
                    let logo = ColorIcon::lookup("Applications", "wiseowl").unwrap();
                    assert_eq!(logo.rgba(48).unwrap().len(), 48 * 48 * 4);
                    48 * 48 * 4
                } else {
                    0
                };
                assert!(ATLAS.len() < base + owl);
            }
        }
    }
    #[test]
    #[cfg(not(feature = "files"))]
    fn gallery_contract() {
        use gallery::{catalog, Preview};
        let terminal = catalog(Some("Applications"), "TERMINAL", 24)
            .next()
            .unwrap();
        assert!(terminal.monitor(24));
        assert_eq!(terminal.name(), "utilities-terminal");
        let mut code = std::string::String::new();
        terminal.example(&mut code).unwrap();
        assert!(code.contains("utilities-terminal"));
        assert_eq!(
            catalog(Some("Navigation"), "Search", 18)
                .next()
                .unwrap()
                .name(),
            "Search"
        );
        assert!(Preview::Glyph(Symbol::SaveAs)
            .source()
            .0
            .contains("save-as"));
        if cfg!(any(feature = "gallery", feature = "viewer")) {
            assert_eq!(catalog(None, "", 24).count(), SYMBOLS.len() + COLORS.len());
            assert!(core::ptr::eq(
                Symbol::Play.mask(Provider::Tabler, 24).unwrap(),
                Symbol::StartService.mask(Provider::Tabler, 24).unwrap()
            ));
            for other in [
                Symbol::Save,
                Symbol::Download,
                Symbol::Export,
                Symbol::Share,
            ] {
                for size in [16, 18, 20, 24] {
                    if cfg!(feature = "viewer") || size == 24 {
                        assert_ne!(
                            Symbol::SaveAs.mask(Provider::Tabler, size).unwrap(),
                            other.mask(Provider::Tabler, size).unwrap()
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn coverage_over_light_dark_gold_and_disabled() {
        for background in [
            Color::rgb(12, 14, 16),
            Color::rgb(255, 255, 255),
            Color::rgb(250, 184, 40),
        ] {
            for ink in [
                Color::rgb(0, 0, 0),
                Color::rgb(255, 255, 255),
                Color::rgba(110, 130, 150, 128),
            ] {
                let mut pixels = [background.0; 3];
                paint(
                    &mut Canvas::new(&mut pixels, 3, 3, 1),
                    Rect::new(0, 0, 3, 1),
                    &[0, 128, 255],
                    Some(ink),
                );
                assert_eq!(pixels[0], background.0);
                assert_eq!(
                    pixels[1],
                    Color::rgba(ink.r(), ink.g(), ink.b(), ink.a().div_ceil(2))
                        .blend_over(background)
                        .0
                );
                assert_eq!(pixels[2], ink.blend_over(background).0);
            }
        }
    }
    #[test]
    fn repeated_lookup_and_draw() {
        use std::time::Instant;
        let mut pixels = [0xff112233; 400];
        let mut canvas = Canvas::new(&mut pixels, 20, 20, 20);
        for run in 0..5 {
            let start = Instant::now();
            for _ in 0..20000 {
                core::hint::black_box(
                    core::hint::black_box(test_symbol())
                        .mask(Provider::Tabler, 20)
                        .unwrap(),
                );
            }
            let lookup = start.elapsed();
            let start = Instant::now();
            for _ in 0..20000 {
                test_symbol().draw(
                    &mut canvas,
                    Provider::Tabler,
                    Rect::new(0, 0, 20, 20),
                    Color::rgb(240, 240, 240),
                );
                core::hint::black_box(&canvas.pixels);
            }
            std::println!(
                "run={run} lookup={:?} draw={:?}",
                lookup / 20000,
                start.elapsed() / 20000
            );
        }
    }
    #[test]
    #[cfg(feature = "viewer")]
    fn coverage_and_face_identity() {
        for (index, entry) in SYMBOLS.iter().enumerate() {
            assert_eq!(Symbol::lookup(entry.id), Some(entry.symbol));
            assert_eq!(index, entry.symbol as usize);
            for provider in &PROVIDERS[..3] {
                for size in SIZES {
                    let mask = entry.symbol.mask(*provider, size);
                    if matches!(
                        (entry.symbol, *provider),
                        (
                            Symbol::Unpin | Symbol::Unmount | Symbol::Mount | Symbol::Busy,
                            Provider::Regular | Provider::Outlined
                        )
                    ) {
                        assert!(mask.is_none());
                        continue;
                    }
                    let bytes = mask.unwrap();
                    assert_eq!(bytes.len(), (size * size) as usize);
                    assert!(bytes.iter().any(|alpha| *alpha != 0));
                }
            }
        }
        assert_eq!(Symbol::Terminal.code(Provider::Regular), Some(0xeb8e));
        assert_eq!(Symbol::Refresh.code(Provider::Outlined), Some(0xe5d5));
        assert_eq!(
            Symbol::Home.code(Provider::Regular),
            Symbol::Home.code(Provider::Outlined)
        );
        assert_ne!(
            Symbol::Home.mask(Provider::Regular, 20),
            Symbol::Home.mask(Provider::Outlined, 20)
        );
        assert_eq!(Symbol::Terminal.code(Provider::Tabler), None);
        assert_eq!(Symbol::Home.mask(Provider::Regular, 19), None);
        assert_eq!(Symbol::lookup("missing"), None);
    }
    #[test]
    #[cfg(feature = "viewer")]
    fn alias_fallback_and_reuse() {
        let folder = ColorIcon::lookup("Places", "directory").unwrap();
        assert!(core::ptr::eq(
            folder,
            ColorIcon::lookup("Places", "folder").unwrap()
        ));
        assert!(ColorIcon::resolve("Places", "../folder").1);
        assert_eq!(
            ColorIcon::lookup("MIME", "application/pdf").unwrap().name,
            "application-pdf"
        );
        assert!(core::ptr::eq(
            Symbol::Save.mask(Provider::Regular, 24).unwrap(),
            Symbol::Save.mask(Provider::Regular, 24).unwrap()
        ));
    }
    #[test]
    fn tint_changes_channels_not_geometry() {
        let mut pixels = [0xff000000; 400];
        let draw = |pixels: &mut [u32], color| {
            test_symbol().draw(
                &mut Canvas::new(pixels, 20, 20, 20),
                Provider::Tabler,
                Rect::new(0, 0, 20, 20),
                color,
            )
        };
        assert!(draw(&mut pixels, Color::rgb(255, 0, 0)));
        let red = pixels;
        pixels.fill(0xff000000);
        assert!(draw(&mut pixels, Color::rgb(0, 255, 0)));
        assert_ne!(red, pixels);
        for (first, second) in red.iter().zip(pixels) {
            assert_eq!((first >> 16) & 255, (second >> 8) & 255)
        }
    }
    #[test]
    #[cfg(feature = "viewer")]
    fn hosted_paint_cost() {
        use std::time::Instant;
        let mut pixels = [0xff000000; 576];
        let mut canvas = Canvas::new(&mut pixels, 24, 24, 24);
        for provider in PROVIDERS.into_iter().map(Some).chain([None]) {
            let mut paint = || {
                if let Some(face) = provider {
                    Symbol::Home.draw(
                        &mut canvas,
                        face,
                        Rect::new(0, 0, 24, 24),
                        Color::rgb(255, 255, 255),
                    );
                } else {
                    COLORS[0].draw(&mut canvas, Rect::new(0, 0, 24, 24));
                }
                core::hint::black_box(&canvas.pixels);
            };
            let start = Instant::now();
            paint();
            let first = start.elapsed();
            let start = Instant::now();
            for _ in 0..20000 {
                paint()
            }
            std::println!(
                "{provider:?} first={first:?} repeat={:?}",
                start.elapsed() / 20000
            );
        }
    }
}
