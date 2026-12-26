//! First-party application identity assets used by Vortex surfaces.

use crate::AppId;

pub(crate) const RABBIT_REGULAR: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/scalable/rappid-rabbit.svg");
pub(crate) const MELODY_MINA_REGULAR: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/melody-mina.svg");
pub(crate) const WISE_OWL_REGULAR: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/scalable/wise-owl.svg");

pub(crate) const RABBIT_SYMBOLIC: Option<&[u8]> = None;
pub(crate) const MELODY_MINA_SYMBOLIC: Option<&[u8]> = None;
pub(crate) const WISE_OWL_SYMBOLIC: Option<&[u8]> = None;

pub(crate) fn regular(app: AppId) -> Option<&'static [u8]> {
    match app {
        AppId::RappidRabbit => Some(RABBIT_REGULAR),
        AppId::WiseOwl => Some(WISE_OWL_REGULAR),
        AppId::MelodyMina => Some(MELODY_MINA_REGULAR),
        _ => None,
    }
}

pub(crate) fn symbolic(app: AppId) -> Option<&'static [u8]> {
    match app {
        AppId::RappidRabbit => RABBIT_SYMBOLIC,
        AppId::WiseOwl => WISE_OWL_SYMBOLIC,
        AppId::MelodyMina => MELODY_MINA_SYMBOLIC,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_party_regular_identity_is_available() {
        assert!(regular(AppId::RappidRabbit).is_some());
        assert!(regular(AppId::WiseOwl).is_some());
        assert!(regular(AppId::MelodyMina).is_some());
        assert!(symbolic(AppId::RappidRabbit).is_none());
    }
}
