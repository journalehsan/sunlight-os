//! Metadata view of format-1 SunApps. This does not admit a bundle for launch.

use super::{
    join_bundle_program, join_path, manifest_values, parse_helios_entry, trim, valid_app_id,
    valid_bundle_relative, valid_dos_entry, RuntimeKind, MAX_BUNDLE_PATH, MAX_PATH,
};

pub const MANIFEST_LIMIT: usize = super::MAX_MANIFEST_BYTES - 1;

#[derive(Debug)]
#[non_exhaustive]
pub struct Metadata<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub version: Option<&'a str>,
    pub kind: &'a str,
    pub runtime: RuntimeKind,
    pub entry: &'a str,
    pub loader: Option<&'a str>,
    pub icon: Option<&'a str>,
}

pub fn metadata(source: &[u8]) -> Result<Metadata<'_>, &'static str> {
    if source.is_empty() || source.len() > MANIFEST_LIMIT || source.contains(&0) {
        return Err("invalid Manifest.toml size or embedded NUL");
    }
    let text = core::str::from_utf8(source).map_err(|_| "Manifest.toml must be UTF-8")?;
    let mut sections = 0;
    for line in text.lines().map(|line| trim(line.as_bytes())) {
        if line.is_empty() || line.starts_with(b"#") {
            continue;
        }
        if line.starts_with(b"[") {
            if !line.ends_with(b"]") {
                return Err("invalid Manifest.toml section");
            }
            let bit = match line {
                b"[bundle]" => 1,
                b"[application]" => 2,
                b"[runtime]" => 4,
                b"[entry]" => 8,
                _ => 0,
            };
            if sections & bit != 0 {
                return Err("duplicate SunApp metadata section");
            }
            sections |= bit;
        } else if !line.contains(&b'=') {
            return Err("expected a Manifest.toml assignment");
        }
    }
    if field(source, b"bundle", b"format")? != Some(b"1") {
        return Err("expected SunApp bundle format 1");
    }
    let id = string_field(source, b"application", b"id")?
        .filter(|id| valid_app_id(id.as_bytes()) && !matches!(*id, "." | ".."))
        .ok_or("missing or invalid application.id")?;
    let name = string_field(source, b"application", b"name")?.ok_or("missing application.name")?;
    let version = string_field(source, b"application", b"version")?;
    let kind = string_field(source, b"application", b"kind")?.ok_or("missing application.kind")?;
    let entry = string_field(source, b"entry", b"executable")?.ok_or("missing entry.executable")?;
    let icon = string_field(source, b"application", b"icon")?;
    if let Some(icon) = icon {
        if !valid_bundle_relative(icon.as_bytes()) {
            return Err("invalid application.icon path");
        }
    }
    let executable = entry.as_bytes();
    let mut loader = None;
    let runtime = match string_field(source, b"runtime", b"type")? {
        Some("windows") => {
            let path =
                string_field(source, b"runtime", b"loader")?.ok_or("missing runtime.loader")?;
            if kind != "terminal"
                || path != "Program/windows-loader"
                || !valid_bundle_relative(executable)
                || !entry.starts_with("Program/")
                || !entry.ends_with(".exe")
            {
                return Err("invalid Windows terminal entry or loader");
            }
            loader = Some(path);
            RuntimeKind::Windows
        }
        Some("helios") => {
            parse_helios_entry(source).map_err(|_| "invalid Helios manifest or Program entry")?;
            RuntimeKind::Helios
        }
        Some("chronos") if valid_dos_entry(executable) => RuntimeKind::Chronos,
        Some("native")
            if valid_bundle_relative(executable.strip_prefix(b"/").unwrap_or(executable)) =>
        {
            RuntimeKind::Native
        }
        Some("chronos" | "native") => {
            return Err("invalid executable path for the declared runtime")
        }
        _ => return Err("missing or unsupported runtime.type"),
    };
    if executable.len() >= MAX_BUNDLE_PATH {
        return Err("entry.executable is too long");
    }
    Ok(Metadata {
        id,
        name,
        version,
        kind,
        runtime,
        entry,
        loader,
        icon,
    })
}

fn field<'a>(
    source: &'a [u8],
    section: &[u8],
    key: &[u8],
) -> Result<Option<&'a [u8]>, &'static str> {
    let mut values = manifest_values(source, section, key);
    let first = values.next();
    if values.next().is_some() {
        return Err("duplicate SunApp metadata field");
    }
    Ok(first)
}

fn string_field<'a>(
    source: &'a [u8],
    section: &[u8],
    key: &[u8],
) -> Result<Option<&'a str>, &'static str> {
    let Some(value) = field(source, section, key)? else {
        return Ok(None);
    };
    let text = value
        .strip_prefix(b"\"")
        .and_then(|value| value.strip_suffix(b"\""))
        .and_then(|value| core::str::from_utf8(value).ok())
        .filter(|value| {
            !value.trim().is_empty() && !value.contains('"') && !value.chars().any(char::is_control)
        })
        .ok_or("expected a nonempty quoted SunApp metadata field")?;
    Ok(Some(text))
}

impl Metadata<'_> {
    /// Resolve only bundled payloads. An absolute native entry refers to an
    /// executable supplied by the base image.
    pub fn payload_path(
        &self,
        bundle: &[u8],
        out: &mut [u8; MAX_PATH],
    ) -> Result<Option<usize>, &'static str> {
        let entry = self.entry.as_bytes();
        match self.runtime {
            RuntimeKind::Native if entry.starts_with(b"/") => Ok(None),
            RuntimeKind::Chronos => {
                // Chronos spells C: with TOML-escaped backslashes. Reject an
                // entry that names only the virtual drive root.
                if entry[2..].iter().all(|byte| *byte == b'\\') {
                    return Err("missing Chronos executable name");
                }
                join_bundle_program(out, bundle, entry)
                    .map(Some)
                    .map_err(|_| "payload path is too long")
            }
            _ => join_path(out, bundle, entry)
                .map(Some)
                .ok_or("payload path is too long"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const WINDOWS: &str =
        include_str!("../../../fixtures/windows/hello-exit42.sunapp/Manifest.toml");

    #[test]
    fn windows_paths() {
        let app = metadata(WINDOWS.as_bytes()).unwrap();
        assert_eq!(app.runtime, RuntimeKind::Windows);
        assert_eq!(app.loader, Some("Program/windows-loader"));
        let mut path = [0; MAX_PATH];
        let len = app
            .payload_path(b"/tmp/test.sunapp", &mut path)
            .unwrap()
            .unwrap();
        assert_eq!(&path[..len], b"/tmp/test.sunapp/Program/hello.exe");
    }

    #[test]
    fn windows_rejects_bad_variants() {
        for (from, to) in [
            ("format = 1", "format = 2"),
            ("terminal", "gui"),
            ("loader =", "other ="),
            ("loader =", "loader = \"Program/windows-loader\"\nloader ="),
            ("Program/windows-loader", "/bin/sh"),
            ("Program/hello.exe", "/hello.exe"),
            ("Program/hello.exe", "Program/../hello.exe"),
            ("Program/hello.exe", "Program/hello.elf"),
        ] {
            assert!(metadata(WINDOWS.replace(from, to).as_bytes()).is_err());
        }
    }
}
