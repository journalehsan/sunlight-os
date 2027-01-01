//! Shared, read-only presentation metadata for SunApp directories.
//!
//! This is deliberately a thin consumer helper over `sun_exec::bundle_inspection`.
//! It never launches a bundle and never treats the `.sunapp` suffix as trust.

extern crate alloc;

use alloc::{string::String, vec::Vec};

use crate::sun_exec::{bundle_inspection, RuntimeKind};

pub const MAX_CACHED_PRESENTATIONS: usize = 64;

pub const MAX_ICON_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentationError {
    InvalidBundlePath,
    InvalidManifest,
    InvalidIconPath,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presentation {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub kind: String,
    pub runtime: RuntimeKind,
    pub entry: String,
    pub icon: Option<String>,
    pub bundle_path: String,
    pub installed: bool,
}

/// Stable identity for a running application instance. PID alone is not
/// sufficient because the kernel may reuse it after process retirement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeIdentity<'a> {
    pub app_id: &'a str,
    pub scope: &'a str,
    pub bundle_path: &'a str,
    pub pid: u64,
    pub process_generation: u64,
    pub session: u64,
    pub launch_instance: u64,
}

impl RuntimeIdentity<'_> {
    pub fn cache_key(&self) -> (u64, u64, u64) {
        (self.pid, self.process_generation, self.session)
    }
}

/// Resolve a catalog entry by stable id and scope. Duplicate ids across
/// installation scopes remain ambiguous unless the caller supplies a scope.
pub fn resolve_catalog_entry<'a>(
    entries: &'a [crate::sunapp_catalog::Entry<'a>],
    app_id: &str,
    scope: Option<crate::sunapp_catalog::Scope>,
) -> Option<&'a crate::sunapp_catalog::Entry<'a>> {
    let mut found = None;
    for entry in entries {
        if entry.id != app_id || scope.is_some_and(|wanted| entry.scope != wanted) {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(entry);
    }
    found
}

/// Bounded cache invalidation predicate shared by desktop consumers.
pub fn invalidates_cache(
    notification: &sunlight_ipc::sunapp_catalog::Notification,
    scope: Option<crate::sunapp_catalog::Scope>,
    app_id_hash: u64,
) -> bool {
    if !notification.valid() {
        return false;
    }
    let scope_matches = scope.map_or(true, |wanted| {
        notification.scope == 0
            || (notification.scope
                == match wanted {
                    crate::sunapp_catalog::Scope::System => 1,
                    crate::sunapp_catalog::Scope::User => 2,
                })
    });
    scope_matches && (notification.id_hash == 0 || notification.id_hash == app_id_hash)
}

impl Presentation {
    pub fn inspect(bundle_path: &str, manifest: &[u8]) -> Result<Self, PresentationError> {
        if !valid_bundle_path(bundle_path) {
            return Err(PresentationError::InvalidBundlePath);
        }
        let metadata = bundle_inspection::metadata(manifest)
            .map_err(|_| PresentationError::InvalidManifest)?;
        let icon = metadata.icon.map(String::from);
        if let Some(icon_path) = icon.as_deref() {
            if !valid_icon_path(icon_path) {
                return Err(PresentationError::InvalidIconPath);
            }
        }
        Ok(Self {
            id: String::from(metadata.id),
            name: String::from(metadata.name),
            version: metadata.version.map(String::from),
            kind: String::from(metadata.kind),
            runtime: metadata.runtime,
            entry: String::from(metadata.entry),
            icon,
            bundle_path: String::from(bundle_path),
            installed: bundle_path.starts_with("/Applications/"),
        })
    }

    pub fn icon_path(&self) -> Option<String> {
        self.icon.as_deref().and_then(|icon| {
            let mut path = String::with_capacity(self.bundle_path.len() + icon.len() + 1);
            path.push_str(self.bundle_path.trim_end_matches('/'));
            path.push('/');
            path.push_str(icon);
            valid_icon_path(icon).then_some(path)
        })
    }

    pub fn type_label(&self) -> &'static str {
        "Sunlight Application"
    }
}

pub fn valid_bundle_path(path: &str) -> bool {
    path.starts_with('/') && path.ends_with(".sunapp") && !path.contains("..")
}

pub fn valid_icon_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains("..")
        && !path.as_bytes().contains(&0)
        && path.split('/').all(|part| !part.is_empty() && part != ".")
}

pub fn display_name<'a>(
    presentation: Option<&'a Presentation>,
    filesystem_name: &'a str,
) -> &'a str {
    presentation
        .map(|item| item.name.as_str())
        .unwrap_or(filesystem_name)
}

pub fn supported_icon_path(path: &str) -> bool {
    path.ends_with(".svg")
        || path.ends_with(".SVG")
        || path.ends_with(".tga")
        || path.ends_with(".TGA")
        || path.ends_with(".simg")
        || path.ends_with(".SIMG")
        || path.ends_with(".png")
        || path.ends_with(".PNG")
}

pub fn resolve_registry_entry<'a>(
    process_id: &[u8],
    registry: &'a [crate::sun_exec::ApplicationRegistryEntry],
) -> Option<&'a crate::sun_exec::ApplicationRegistryEntry> {
    registry.iter().find(|entry| {
        entry.canonical_id().as_bytes() == process_id
            || entry.executable().rsplit(|byte| *byte == b'/').next() == Some(process_id)
    })
}

pub fn cache_key(presentation: &Presentation) -> Vec<u8> {
    let mut key = Vec::with_capacity(presentation.bundle_path.len() + 1);
    key.extend_from_slice(presentation.bundle_path.as_bytes());
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &[u8] = br#"
[bundle]
format = 1
[application]
id = "org.example.demo"
name = "Demo"
version = "1.2.3"
kind = "gui"
icon = "Resources/icon.tga"
[runtime]
type = "native"
[entry]
executable = "Program/demo"
"#;

    #[test]
    fn valid_manifest_becomes_shared_presentation() {
        let item = Presentation::inspect("/Applications/Demo.sunapp", MANIFEST).unwrap();
        assert_eq!(item.name, "Demo");
        assert_eq!(item.type_label(), "Sunlight Application");
        assert_eq!(
            item.icon_path().as_deref(),
            Some("/Applications/Demo.sunapp/Resources/icon.tga")
        );
        assert!(item.installed);
    }

    #[test]
    fn malformed_bundle_and_icon_are_rejected() {
        assert!(matches!(
            Presentation::inspect("/tmp/../Demo.sunapp", MANIFEST),
            Err(PresentationError::InvalidBundlePath)
        ));
        let unsafe_manifest = br#"
[bundle]
format = 1
[application]
id = "org.example.demo"
name = "Demo"
kind = "gui"
icon = "../icon.tga"
[runtime]
type = "native"
[entry]
executable = "Program/demo"
"#;
        assert!(matches!(
            Presentation::inspect("/tmp/Demo.sunapp", unsafe_manifest),
            Err(PresentationError::InvalidIconPath | PresentationError::InvalidManifest)
        ));
    }

    #[test]
    fn runtime_identity_separates_pid_reuse_and_sessions() {
        let first = RuntimeIdentity {
            app_id: "org.example.demo",
            scope: "user",
            bundle_path: "/home/u/Applications/Demo.sunapp",
            pid: 42,
            process_generation: 7,
            session: 11,
            launch_instance: 1,
        };
        let reused = RuntimeIdentity {
            process_generation: 8,
            ..first
        };
        assert_ne!(first.cache_key(), reused.cache_key());
    }

    #[test]
    fn duplicate_ids_require_scope() {
        let entries = [
            crate::sunapp_catalog::Entry {
                id: "org.example.demo",
                name: "System Demo",
                version: None,
                description: None,
                scope: crate::sunapp_catalog::Scope::System,
                bundle_path: "/Applications/Demo.sunapp",
                entrypoint: "Program/demo",
                managed_windows: false,
                runtime: RuntimeKind::Native,
                application_type: crate::sunapp_catalog::ApplicationType::Graphical,
                icon: Some("Resources/icon.svg"),
                launchable: true,
            },
            crate::sunapp_catalog::Entry {
                id: "org.example.demo",
                name: "User Demo",
                version: None,
                description: None,
                scope: crate::sunapp_catalog::Scope::User,
                bundle_path: "/home/u/Applications/Demo.sunapp",
                entrypoint: "Program/demo",
                managed_windows: false,
                runtime: RuntimeKind::Native,
                application_type: crate::sunapp_catalog::ApplicationType::Graphical,
                icon: Some("Resources/icon.svg"),
                launchable: true,
            },
        ];
        assert!(resolve_catalog_entry(&entries, "org.example.demo", None).is_none());
        assert_eq!(
            resolve_catalog_entry(
                &entries,
                "org.example.demo",
                Some(crate::sunapp_catalog::Scope::User)
            )
            .unwrap()
            .bundle_path,
            "/home/u/Applications/Demo.sunapp"
        );
    }

    #[test]
    fn cache_invalidation_is_targeted_and_fail_closed() {
        let all = sunlight_ipc::sunapp_catalog::Notification::all(9);
        assert!(invalidates_cache(
            &all,
            Some(crate::sunapp_catalog::Scope::User),
            4
        ));
        let mut targeted = all;
        targeted.id_hash = 5;
        assert!(!invalidates_cache(
            &targeted,
            Some(crate::sunapp_catalog::Scope::User),
            4
        ));
        targeted.version = 0;
        assert!(!invalidates_cache(
            &targeted,
            Some(crate::sunapp_catalog::Scope::User),
            5
        ));
    }
}
