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
            runtime: RuntimeKind::Native,
            application_type: ApplicationType::Unknown,
            icon: None,
            launchable: false,
        }; 2];
        let count = discover(&candidates, &mut entries).unwrap();
        assert_eq!(count, 1);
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
