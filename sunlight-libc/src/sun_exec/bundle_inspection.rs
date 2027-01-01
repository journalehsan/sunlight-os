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
    pub gnu_pie: bool,
    pub entry: &'a str,
    pub loader: Option<&'a str>,
    /// Validated managed PE dependency list. Legacy fixtures have none.
    pub windows_libraries: Option<&'a str>,
    /// Request for the invoking CLI's standard streams. No descriptor grants.
    pub windows_stdio: bool,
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
    let mut windows_libraries = None;
    let runtime = match string_field(source, b"runtime", b"type")? {
        Some("windows") => {
            let path =
                string_field(source, b"runtime", b"loader")?.ok_or("missing runtime.loader")?;
            windows_libraries = windows_profile(source, kind)?;
            if path != "Program/windows-loader"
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
        gnu_pie: runtime == RuntimeKind::Helios
            && super::gnu_profile(source).map_err(|_| "invalid ABI")?,
        entry,
        loader,
        windows_libraries,
        windows_stdio: windows_libraries.is_some()
            && kind == "terminal"
            && string_field(source, b"runtime", b"permissions")?
                == Some("bundle-read,private-state,stdio"),
        icon,
    })
}

fn windows_profile<'a>(source: &'a [u8], kind: &str) -> Result<Option<&'a str>, &'static str> {
    let get = |key| string_field(source, b"runtime", key);
    let profile = (
        get(b"format")?,
        get(b"architecture")?,
        get(b"subsystem")?,
        get(b"environment")?,
        get(b"permissions")?,
        get(b"libraries")?,
    );
    if profile == (None, None, None, None, None, None) && kind == "terminal" {
        return Ok(None);
    }
    let (
        Some("pe"),
        Some("x86_64"),
        Some(subsystem),
        Some("private"),
        Some("bundle-read" | "bundle-read,private-state,stdio"),
        Some(libraries),
    ) = profile
    else {
        return Err("unsupported Windows runtime profile");
    };
    if !matches!((kind, subsystem), ("terminal", "console") | ("gui", "gui"))
        || libraries.len() > super::MAX_ARG_LEN
        || libraries.split(',').any(|dll| {
            !dll.ends_with(".dll")
                || dll.starts_with('.')
                || !dll
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        })
        || field(source, b"entry", b"arguments")?.is_some_and(|args| args != b"[]")
    {
        return Err("invalid Windows subsystem, dependencies or arguments");
    }
    Ok(Some(libraries))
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

pub(super) fn string_field<'a>(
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
    fn managed_windows_profile() {
        let source = include_str!("../../../fixtures/windows/SevenZip.sunapp/Manifest.toml");
        let app = metadata(source.as_bytes()).unwrap();
        assert_eq!(app.windows_libraries.unwrap().split(',').count(), 5);
        assert_eq!(app.kind, "terminal");
        let gui = source.replace("terminal", "gui").replace("console", "gui");
        assert_eq!(metadata(gui.as_bytes()).unwrap().kind, "gui");
        for (from, to) in [
            ("console", "gui"),
            ("x86_64", "arm64"),
            ("private", "inherit"),
            ("bundle-read", "home"),
            ("kernel32.dll", "../kernel32.dll"),
            ("libraries =", "unknown ="),
            ("format = \"pe\"", "format = \"elf\""),
        ] {
            assert!(metadata(source.replace(from, to).as_bytes()).is_err());
        }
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

/// Format 1 console argv. Literal quoted UTF-8 only, never shell syntax.
/// The limit leaves room for argv[0] and the syscall terminator.
pub fn console_args(source: &[u8]) -> Result<[&str; 8], &'static str> {
    let mut args = [""; 8];
    let Some(raw) = field(source, b"entry", b"arguments")? else {
        return Ok(args);
    };
    let mut rest = core::str::from_utf8(raw)
        .map_err(|_| "invalid UTF-8")?
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or("expected array")?
        .trim();
    if rest.is_empty() {
        return Ok(args);
    }
    for slot in &mut args {
        let (value, tail) = rest
            .strip_prefix('"')
            .and_then(|s| s.split_once('"'))
            .ok_or("expected literal")?;
        if value.is_empty()
            || value.len() > super::MAX_ARG_LEN
            || value.contains('\\')
            || value.chars().any(char::is_control)
        {
            return Err("invalid argument");
        }
        *slot = value;
        if tail.trim().is_empty() {
            return Ok(args);
        }
        rest = tail
            .trim_start()
            .strip_prefix(',')
            .ok_or("expected comma")?
            .trim_start();
    }
    Err("too many arguments")
}

#[test]
fn literal_console_arguments() {
    extern crate std;
    assert_eq!(
        console_args(
            br#"[entry]
arguments = ["a b", "x,;$(y)"]"#
        )
        .unwrap()[..2],
        ["a b", "x,;$(y)"]
    );
    for bad in [
        "[foo]",
        "[\"x\",]",
        "[\"x\" \"y\"]",
        "[]\narguments=[]",
        "[\"a\\b\"]",
    ] {
        assert!(console_args(std::format!("[entry]\narguments={bad}").as_bytes()).is_err())
    }
    let source = include_str!("../../../Btop.sunapp/Manifest.toml");
    assert!(metadata(
        source
            .replace("Resources/icon.tga", "../icon.tga")
            .as_bytes()
    )
    .is_err());
}

/// Only an explicit opt-in on a system registry entry produces a virtual
/// shortcut. Never turn arbitrary desktop files into installed shortcuts.
pub fn desktop_shortcut(source: &[u8]) -> bool {
    field(source, b"application", b"desktop_shortcut") == Ok(Some(b"true".as_slice()))
        && metadata(source).is_ok_and(|m| m.runtime == RuntimeKind::Helios && m.kind == "terminal")
}
