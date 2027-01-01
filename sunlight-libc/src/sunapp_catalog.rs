//! Shared, read-only SunApp catalog discovery and deterministic serialization.
//!
//! Discovery consumes authoritative directory snapshots supplied by the VFS
//! owner. It never executes bundles and never trusts caller-provided identity.

use crate::sun_exec::bundle_inspection;
use crate::sun_exec::RuntimeKind;

pub const CATALOG_SCHEMA_VERSION: u16 = 1;
pub const CATALOG_VFS_PATH: &[u8] = b"/run/sunlight/apps/catalog.json";
pub const MAX_APPLICATIONS: usize = 1024;
pub const MAX_CATALOG_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    System,
    User,
}

impl Scope {
    const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::User => "user",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationType {
    Graphical,
    Terminal,
    Background,
    Unknown,
}

impl ApplicationType {
    fn from_manifest(kind: &str) -> Self {
        match kind {
            "gui" | "windowed" => Self::Graphical,
            "terminal" | "terminal-window" => Self::Terminal,
            "background" => Self::Background,
            _ => Self::Unknown,
        }
    }
    const fn as_str(self) -> &'static str {
        match self {
            Self::Graphical => "graphical",
            Self::Terminal => "terminal",
            Self::Background => "background",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate<'a> {
    pub scope: Scope,
    pub bundle_path: &'a str,
    pub manifest: &'a [u8],
    pub executable_present: bool,
    pub icon_present: bool,
    pub hidden_or_staging: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub version: Option<&'a str>,
    pub description: Option<&'a str>,
    pub scope: Scope,
    pub bundle_path: &'a str,
    pub entrypoint: &'a str,
    pub managed_windows: bool,
    pub runtime: RuntimeKind,
    pub application_type: ApplicationType,
    pub icon: Option<&'a str>,
    pub launchable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Catalog<'a> {
    pub generation: u64,
    pub entries: &'a [Entry<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscoveryError {
    TooMany,
    InvalidPath,
    InvalidBundle,
    DuplicateId,
    MissingExecutable,
    InvalidIcon,
}

pub fn discover<'a>(
    candidates: &[Candidate<'a>],
    entries: &mut [Entry<'a>],
) -> Result<usize, DiscoveryError> {
    let mut count = 0;
    for candidate in candidates {
        if candidate.hidden_or_staging || !candidate.bundle_path.ends_with(".sunapp") {
            continue;
        }
        if candidate.bundle_path.contains("..") || !candidate.bundle_path.starts_with('/') {
            return Err(DiscoveryError::InvalidPath);
        }
        if count == entries.len() || count == MAX_APPLICATIONS {
            return Err(DiscoveryError::TooMany);
        }
        let metadata = bundle_inspection::metadata(candidate.manifest)
            .map_err(|_| DiscoveryError::InvalidBundle)?;
        if let Some(icon) = metadata.icon {
            if !candidate.icon_present || icon.contains("..") || icon.starts_with('/') {
                return Err(DiscoveryError::InvalidIcon);
            }
        }
        if entries[..count].iter().any(|entry| entry.id == metadata.id) {
            return Err(DiscoveryError::DuplicateId);
        }
        entries[count] = Entry {
            id: metadata.id,
            name: metadata.name,
            version: metadata.version,
            description: None,
            scope: candidate.scope,
            bundle_path: candidate.bundle_path,
            entrypoint: metadata.entry,
            managed_windows: metadata.windows_libraries.is_some(),
            runtime: metadata.runtime,
            application_type: ApplicationType::from_manifest(metadata.kind),
            icon: metadata.icon,
            launchable: candidate.executable_present,
        };
        count += 1;
    }
    entries[..count].sort_by(|left, right| left.id.as_bytes().cmp(right.id.as_bytes()));
    Ok(count)
}

pub fn write_json(catalog: &Catalog<'_>, output: &mut [u8]) -> Result<usize, ()> {
    let mut writer = JsonWriter {
        output,
        position: 0,
    };
    writer.raw(b"{\"schema_version\":1,\"generation\":")?;
    writer.number(catalog.generation)?;
    writer.raw(b",\"applications\":[")?;
    for (index, entry) in catalog.entries.iter().enumerate() {
        if index != 0 {
            writer.raw(b",")?;
        }
        writer.raw(b"{\"id\":")?;
        writer.string(entry.id)?;
        writer.raw(b",\"name\":")?;
        writer.string(entry.name)?;
        if let Some(version) = entry.version {
            writer.raw(b",\"version\":")?;
            writer.string(version)?;
        }
        writer.raw(b",\"scope\":")?;
        writer.string(entry.scope.as_str())?;
        writer.raw(b",\"type\":")?;
        writer.string(entry.application_type.as_str())?;
        writer.raw(b",\"bundle_path\":")?;
        writer.string(entry.bundle_path)?;
        writer.raw(b",\"entrypoint\":")?;
        writer.string(entry.entrypoint)?;
        writer.raw(b",\"runtime\":")?;
        writer.string(match entry.runtime {
            RuntimeKind::Helios => "helios",
            RuntimeKind::Windows => "windows",
            RuntimeKind::Chronos => "chronos",
            RuntimeKind::Native => "native",
        })?;
        writer.raw(b",\"launchable\":")?;
        writer.raw(if entry.launchable { b"true" } else { b"false" })?;
        if let Some(icon) = entry.icon {
            writer.raw(b",\"icon\":")?;
            writer.string(icon)?;
        }
        writer.raw(b"}")?;
    }
    writer.raw(b"]}")?;
    Ok(writer.position)
}

struct JsonWriter<'a> {
    output: &'a mut [u8],
    position: usize,
}
impl JsonWriter<'_> {
    fn raw(&mut self, bytes: &[u8]) -> Result<(), ()> {
        let end = self.position.checked_add(bytes.len()).ok_or(())?;
        if end > self.output.len() || end > MAX_CATALOG_BYTES {
            return Err(());
        }
        self.output[self.position..end].copy_from_slice(bytes);
        self.position = end;
        Ok(())
    }
    fn number(&mut self, value: u64) -> Result<(), ()> {
        let mut buf = [0u8; 20];
        let mut n = value;
        let mut index = buf.len();
        loop {
            index -= 1;
            buf[index] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        self.raw(&buf[index..])
    }
    fn string(&mut self, value: &str) -> Result<(), ()> {
        self.raw(b"\"")?;
        for byte in value.bytes() {
            match byte {
                b'\\' => self.raw(b"\\\\")?,
                b'\"' => self.raw(b"\\\"")?,
                b'\n' => self.raw(b"\\n")?,
                b'\r' => self.raw(b"\\r")?,
                b'\t' => self.raw(b"\\t")?,
                0..=0x1f => return Err(()),
                _ => self.raw(&[byte])?,
            }
        }
        self.raw(b"\"")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MANIFEST: &[u8] = b"[bundle]\nformat = 1\n[application]\nid = \"org.example.app\"\nname = \"Example\"\nversion = \"1.0\"\nkind = \"terminal\"\nicon = \"Resources/icon.svg\"\n[runtime]\ntype = \"helios\"\n[entry]\nexecutable = \"Program/app\"\n";
    #[test]
    fn discovery_filters_hidden_and_serializes_deterministically() {
        let candidates = [
            Candidate {
                scope: Scope::User,
                bundle_path: "/home/u/Applications/Example.sunapp",
                manifest: MANIFEST,
                executable_present: true,
                icon_present: true,
                hidden_or_staging: false,
            },
            Candidate {
                scope: Scope::User,
                bundle_path: "/home/u/Applications/.sunpkg-staging.sunapp",
                manifest: MANIFEST,
                executable_present: true,
                icon_present: true,
                hidden_or_staging: true,
            },
        ];
        let mut entries = [Entry {
            id: "",
            name: "",
            version: None,
            description: None,
            scope: Scope::User,
            bundle_path: "",
            entrypoint: "",
            managed_windows: false,
            runtime: RuntimeKind::Native,
            application_type: ApplicationType::Unknown,
            icon: None,
            launchable: false,
        }; 2];
        let count = discover(&candidates, &mut entries).unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            lookup(&entries[..count], b"org.example.app"),
            Some(&entries[0])
        );
        assert_eq!(lookup(&entries[..count], b"app"), Some(&entries[0]));
        entries[1] = Entry {
            id: "org.example.other",
            ..entries[0]
        };
        assert_eq!(lookup(&entries, b"app"), None);
        entries[1].scope = Scope::System;
        assert_eq!(lookup(&entries, b"app"), Some(&entries[1]));
        entries[1].runtime = RuntimeKind::Windows;
        entries[1].entrypoint = "Program/7za.exe";
        assert_eq!(lookup(&entries, b"7za"), None);
        entries[1].managed_windows = true;
        assert_eq!(lookup(&entries, b"7za"), Some(&entries[1]));
        assert_eq!(lookup(&entries, b"7za.exe"), None);
        let catalog = Catalog {
            generation: 7,
            entries: &entries[..count],
        };
        let mut json = [0u8; 1024];
        let length = write_json(&catalog, &mut json).unwrap();
        assert!(core::str::from_utf8(&json[..length])
            .unwrap()
            .contains("org.example.app"));
    }
    #[test]
    fn invalid_icon_and_missing_payload_are_safe() {
        let candidates = [Candidate {
            scope: Scope::System,
            bundle_path: "/Applications/Example.sunapp",
            manifest: MANIFEST,
            executable_present: false,
            icon_present: false,
            hidden_or_staging: false,
        }];
        let mut entries = [Entry {
            id: "",
            name: "",
            version: None,
            description: None,
            scope: Scope::System,
            bundle_path: "",
            entrypoint: "",
            managed_windows: false,
            runtime: RuntimeKind::Native,
            application_type: ApplicationType::Unknown,
            icon: None,
            launchable: false,
        }; 1];
        assert_eq!(
            discover(&candidates, &mut entries),
            Err(DiscoveryError::InvalidIcon)
        );
    }
}

/// Resolve exact IDs before terminal executable aliases within each scope.
/// A conflicting alias is never resolved by directory enumeration order.
pub fn lookup<'a>(entries: &'a [Entry<'a>], command: &[u8]) -> Option<&'a Entry<'a>> {
    for scope in [Scope::System, Scope::User] {
        let eligible = || entries.iter().filter(|e| e.scope == scope && e.launchable);
        if let Some(entry) = eligible().find(|e| e.id.as_bytes() == command) {
            return Some(entry);
        }
        let mut aliases = eligible().filter(|e| {
            let Some(name) = e.entrypoint.strip_prefix("Program/") else {
                return false;
            };
            e.application_type == ApplicationType::Terminal && match e.runtime {
                RuntimeKind::Helios => name.as_bytes() == command,
                RuntimeKind::Windows if e.managed_windows => name.strip_suffix(".exe")
                    .is_some_and(|stem| !stem.is_empty() && stem.as_bytes() == command),
                _ => false,
            }
        });
        if let Some(entry) = aliases.next() {
            return aliases.next().is_none().then_some(entry);
        }
    }
    None
}

#[cfg(feature = "file-ops")]
pub fn with_snapshot<T>(uid: u64, visit: impl FnOnce(&[Entry<'_>]) -> T) -> Option<T> {
    snapshot(uid, None, visit)
}

#[cfg(feature = "file-ops")]
pub fn snapshot<T>(uid: u64, selected: Option<Scope>, visit: impl FnOnce(&[Entry<'_>]) -> T) -> Option<T> {
    extern crate alloc;
    use crate::{file_ops, stat, FT_FILE, MAX_PATH};
    use alloc::{format, vec::Vec};
    let home = file_ops::home_for_uid(uid).map(|path| format!("{path}/Applications"));
    let mut bundles = Vec::new();
    let mut manifest_bytes = 0;
    for (scope, root) in [
        (Scope::System, Some("/Applications")),
        (Scope::User, home.as_deref()),
    ] {
        let Some(root) = root else { continue };
        if selected.is_some_and(|s| s != scope) { continue; }
        let Ok(list) = file_ops::read_directory(root, MAX_APPLICATIONS) else {
            continue;
        };
        for item in list {
            let Ok(name) = core::str::from_utf8(item.name_bytes()) else {
                continue;
            };
            if name.starts_with('.') || !name.ends_with(".sunapp") || name.contains('/') {
                continue;
            }
            let path = format!("{root}/{name}");
            let Ok((bytes, length)) = crate::sun_exec::read_bundle_manifest(path.as_bytes()) else {
                continue;
            };
            manifest_bytes += length;
            if bundles.len() == MAX_APPLICATIONS || manifest_bytes > MAX_CATALOG_BYTES {
                return None;
            }
            bundles.push((scope, path, bytes[..length].to_vec()));
        }
    }
    bundles.sort_unstable_by(|a, b| a.1.cmp(&b.1));
    let mut entries = Vec::<Entry>::new();
    for (scope, path, manifest) in &bundles {
        let Ok(metadata) = bundle_inspection::metadata(manifest) else {
            continue;
        };
        let mut payload = [0; MAX_PATH];
        let executable = match metadata.payload_path(path.as_bytes(), &mut payload) {
            Ok(Some(n)) => &payload[..n],
            Ok(None) => metadata.entry.as_bytes(),
            Err(_) => continue,
        };
        let launchable = stat(executable).is_ok_and(|s| {
            s.file_type == FT_FILE
                && (matches!(metadata.runtime, RuntimeKind::Chronos | RuntimeKind::Windows)
                    || s.mode & 0o111 != 0)
        }) && metadata.loader.is_none_or(|loader| {
            stat(format!("{path}/{loader}").as_bytes())
                .is_ok_and(|s| s.file_type == FT_FILE && s.mode & 0o111 != 0)
        });
        if !launchable {
            continue;
        }
        let icon = metadata.icon.filter(|icon| {
            stat(format!("{path}/{icon}").as_bytes()).is_ok_and(|s| s.file_type == FT_FILE)
        });
        let entry = Entry {
            id: metadata.id,
            name: metadata.name,
            version: metadata.version,
            description: None,
            scope: *scope,
            bundle_path: path,
            entrypoint: metadata.entry,
            managed_windows: metadata.windows_libraries.is_some(),
            runtime: metadata.runtime,
            application_type: ApplicationType::from_manifest(metadata.kind),
            icon,
            launchable,
        };
        if selected.is_some() || !entries.iter().any(|e| e.id == entry.id) {
            entries.push(entry);
        }
    }
    entries.sort_unstable_by_key(|e| e.id);
    Some(visit(&entries))
}

/// Resolve a kernel-attested embedded basename. Never match an alias, user
/// bundle, command line or process display name. Icons are references only.
pub fn embedded_brand(image: &[u8]) -> Option<(&'static str, &'static str, &'static str)> {
    let matches = |path: &[u8]| path.strip_prefix(b"/bin/") == Some(image);
    // Scene is installed both as a native program and as a system SunApp.
    if let Ok(app) = bundle_inspection::metadata(include_bytes!("../../SunlightScene.sunapp/Manifest.toml")) {
        if matches(app.entry.as_bytes()) {
            return Some((app.id, app.name, app.icon?));
        }
    }
    let entry = crate::sun_exec::application_registry().iter().find(|e| matches(e.executable()))?;
    Some((entry.canonical_id(), entry.display_name(), entry.canonical_id()))
}

#[cfg(test)]
#[test]
fn embedded_brands_require_exact_program_names() {
    assert_eq!(embedded_brand(b"melody-mina").unwrap().1,"Melody Mina");
    assert_eq!(embedded_brand(b"sunlight-scene").unwrap().2,"Resources/icon.svg");
    assert_eq!(embedded_brand(b"rappid-rabbit").unwrap().2,"rappid-rabbit");
    for name in [b"rabbit".as_slice(),b"melody",b"../melody-mina",b"private-app"] {
        assert_eq!(embedded_brand(name),None);
    }
}
