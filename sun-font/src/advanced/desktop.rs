//! Bridge for static desktop roles. Keep MiniType metrics for ordinary labels.
//! The mutex protects one lazy catalog per process. No client callbacks run
//! under it and editing snapshots can outlive eviction.
use super::{FontCache, SizedFont};
use crate::FontRole;
use core::cell::RefCell;
use spin::Mutex;
use sunlight_ui::VecText;

static CATALOG: Mutex<Option<RefCell<FontCache<'static>>>> = Mutex::new(None);

pub(crate) fn shaped<T>(
    text: &str,
    role: FontRole,
    use_font: impl FnOnce(&SizedFont<'_, 'static>) -> T,
) -> Option<T> {
    if role == FontRole::Emoji || text.is_ascii() || text.len() > 4096 ||
        !text.chars().any(|ch| matches!(ch, '\u{300}'..='\u{36f}' | '\u{600}'..='\u{6ff}' | '\u{750}'..='\u{77f}' | '\u{870}'..='\u{8ff}')) {
        return None;
    }
    let size = match role {
        FontRole::UiSmall => 11,
        FontRole::UiLarge | FontRole::SerifRegular => 16,
        FontRole::UiTitle => 18,
        FontRole::MonoRegular | FontRole::MonoMedium => 14,
        _ => 13,
    };
    let mut catalog = CATALOG.lock();
    let context = catalog.get_or_insert_with(|| {
        RefCell::new(
            FontCache::new(&[
                include_bytes!("../../../docs/fonts/Inter/static/Inter_18pt-Regular.ttf"),
                include_bytes!("../../../sunlight-clipman/fonts/NotoNaskhArabic-Regular.ttf"),
            ])
            .expect("bundled desktop fonts"),
        )
    });
    let font = SizedFont::new(context, size, 0)?;
    // Multi-paragraph input is outside the single-line role contract.
    if font.measure_w(text) == u32::MAX {
        return None;
    }
    Some(use_font(&font))
}
