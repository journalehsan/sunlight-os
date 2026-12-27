//! Shared Rabbit document font metrics and canvas configuration.

use sun_font::{FontRole, VecFont};
#[cfg(feature = "dom")]
use sunlight_ui::{widgets::DocumentFontFamily, VecText};
use sunlight_ui::{
    widgets::{DocumentCanvas, DocumentCanvasPresentation},
    Rect,
};

pub static F_UI: VecFont = VecFont(FontRole::UiRegular);
pub static F_SMALL: VecFont = VecFont(FontRole::UiSmall);
pub static F_MONO: VecFont = VecFont(FontRole::MonoRegular);
pub static F_LARGE: VecFont = VecFont(FontRole::UiLarge);
pub static F_SERIF: VecFont = VecFont(FontRole::SerifRegular);

/// Configure the production document painter independently of window chrome.
pub fn browser_canvas<'a>(rect: Rect) -> DocumentCanvas<'a> {
    DocumentCanvas::new(rect, &[])
        .with_presentation(DocumentCanvasPresentation::Browser)
        .with_fonts(Some(&F_LARGE), Some(&F_SMALL), Some(&F_UI), Some(&F_SMALL))
        .with_scene_font_families(Some(&F_SERIF), Some(&F_MONO))
}

#[cfg(feature = "dom")]
pub struct RabbitFonts;

#[cfg(feature = "dom")]
impl crate::render::TextMeasurer for RabbitFonts {
    fn measure_width(&self, text: &str) -> u32 {
        F_UI.measure_w(text)
    }
    fn line_height(&self) -> u32 {
        VecText::line_height(&F_UI)
    }
    fn measure_width_for(&self, family: DocumentFontFamily, text: &str) -> u32 {
        match family {
            DocumentFontFamily::Serif => F_SERIF.measure_w(text),
            DocumentFontFamily::Monospace => F_MONO.measure_w(text),
            DocumentFontFamily::SansSerif => F_UI.measure_w(text),
        }
    }
    fn line_height_for(&self, family: DocumentFontFamily) -> u32 {
        match family {
            DocumentFontFamily::Serif => VecText::line_height(&F_SERIF),
            DocumentFontFamily::Monospace => VecText::line_height(&F_MONO),
            DocumentFontFamily::SansSerif => VecText::line_height(&F_UI),
        }
    }

    fn measure_width_for_size(
        &self,
        family: DocumentFontFamily,
        font_size: u32,
        text: &str,
    ) -> u32 {
        // This must mirror DocumentCanvas::draw_scene.  CSS headings request
        // sizes larger than the installed bitmap/vector faces, so measuring a
        // synthetic 24px advance while painting the 16px large face leaves a
        // visible gap after every word.
        match family {
            DocumentFontFamily::Serif => F_SERIF.measure_w(text),
            DocumentFontFamily::Monospace => F_MONO.measure_w(text),
            DocumentFontFamily::SansSerif if font_size >= 24 => F_LARGE.measure_w(text),
            DocumentFontFamily::SansSerif => F_UI.measure_w(text),
        }
    }
}

#[cfg(feature = "dom")]
pub static RABBIT_FONTS: RabbitFonts = RabbitFonts;
