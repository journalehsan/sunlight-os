//! Presentation identity only. This table never authorizes a launch or an alias.
#[derive(Clone, Copy)]
pub struct Identity {
    pub canonical: &'static str,
    pub manifest: Option<&'static str>,
    pub name: &'static str,
    pub path: &'static str,
    pub icon_path: &'static str,
}

impl Identity {
    /// These symbolic assets use a fixed near-white foreground in the source theme.
    pub fn needs_contrast(self) -> bool {
        self.icon_path.ends_with("/clock-app-symbolic.svg")
            || self.icon_path.ends_with("/audio-input-microphone.svg")
    }
}

// Discard search and rendering data in non-graphical consumers.
macro_rules! desktop_records {
    ($(AppRecord {
        app_id: AppId::$key:ident, canonical: $id:literal, manifest: $manifest:expr,
        name: $name:literal, category: $category:expr, aliases: $aliases:expr,
        keywords: $keywords:expr, path: $path:literal, command: $command:expr,
        trace: $trace:expr, icon: asset!($icon:literal), visible: $visible:expr,
    },)*) => {
        $(
            #[allow(non_upper_case_globals)]
            pub const $key: Identity = Identity {
                canonical: $id, manifest: $manifest, name: $name, path: $path, icon_path: $icon,
            };
        )*
        pub static IDENTITIES: &[Identity] = &[$($key,)*];
    };
}
include!("desktop_records.rs");

/// Only use an exact application identity supplied by the process owner.
pub fn by_id(id: &[u8]) -> Option<&'static Identity> {
    IDENTITIES.iter().find(|app| {
        app.canonical.as_bytes() == id || app.manifest.is_some_and(|m| m.as_bytes() == id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_ids_never_match_display_names_or_search_terms() {
        assert_eq!(by_id(b"tasks").unwrap().name, "System Monitor");
        assert_eq!(
            by_id(b"org.sunlight.helios.btop").unwrap().canonical,
            "btop"
        );
        for key in ["System Monitor", "cpu", "/bin/sunlight-tasks", ""] {
            assert!(by_id(key.as_bytes()).is_none());
        }
        for a in IDENTITIES {
            assert_eq!(by_id(a.canonical.as_bytes()).unwrap().path, a.path);
        }
    }
}
