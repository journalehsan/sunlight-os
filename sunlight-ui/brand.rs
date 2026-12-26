//! Canonical SunlightOS brand assets.

use crate::Theme;

pub const HORIZON_REGULAR: &[u8] =
    include_bytes!("../docs/icons/SunlightOS/sunlightos-horizon/sunlightos.svg");
pub const HORIZON_SYMBOLIC: &[u8] =
    include_bytes!("../docs/icons/SunlightOS/sunlightos-horizon/sunlightos-symbolic.svg");
pub const HORIZON_PANEL: &[u8] =
    include_bytes!("../docs/icons/SunlightOS/sunlightos-horizon/sunlightos-panel.svg");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HorizonVariant {
    Regular,
    Symbolic,
    Panel,
}

pub const fn horizon_variant(theme: &Theme) -> HorizonVariant {
    if theme.is_light() {
        HorizonVariant::Symbolic
    } else {
        HorizonVariant::Regular
    }
}

pub const fn horizon(theme: &Theme) -> &'static [u8] {
    match horizon_variant(theme) {
        HorizonVariant::Regular => HORIZON_REGULAR,
        HorizonVariant::Symbolic => HORIZON_SYMBOLIC,
        HorizonVariant::Panel => HORIZON_PANEL,
    }
}

pub const fn horizon_for(variant: HorizonVariant) -> &'static [u8] {
    match variant {
        HorizonVariant::Regular => HORIZON_REGULAR,
        HorizonVariant::Symbolic => HORIZON_SYMBOLIC,
        HorizonVariant::Panel => HORIZON_PANEL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_selection_matches_brand_guidance() {
        assert_eq!(
            horizon_variant(&Theme::sunlight_dark()),
            HorizonVariant::Regular
        );
        assert_eq!(
            horizon_variant(&Theme::sunlight_light()),
            HorizonVariant::Symbolic
        );
        assert!(horizon(&Theme::sunlight_dark()).starts_with(b"<svg"));
        assert!(horizon_for(HorizonVariant::Panel).starts_with(b"<svg"));
    }

    #[test]
    fn bundled_horizon_variants_parse_as_svg() {
        let regular = crate::image::IconImage::parse(HORIZON_REGULAR);
        let symbolic = crate::image::IconImage::parse(HORIZON_SYMBOLIC);
        let panel = crate::image::IconImage::parse(HORIZON_PANEL);
        assert!(regular.is_ok(), "regular Horizon SVG: {regular:?}");
        assert!(symbolic.is_ok(), "symbolic Horizon SVG: {symbolic:?}");
        assert!(panel.is_ok(), "panel Horizon SVG: {panel:?}");
        assert_eq!(regular.unwrap().rasterize(32, 32).unwrap().width, 32);
        assert_eq!(symbolic.unwrap().rasterize(16, 16).unwrap().height, 16);
    }
}
