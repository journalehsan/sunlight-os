//! User-owned shortcut contracts shared by Files, Vortex, and launch tools.

use crate::desktop_entry;

pub const MAX_SHORTCUT_PATH: usize = 256;
pub const MAX_SHORTCUT_NAME: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
    SunApp,
    Executable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut<'a> {
    pub name: &'a [u8],
    pub app_id: Option<&'a [u8]>,
    pub target: &'a [u8],
    pub icon: Option<&'a [u8]>,
    pub terminal: bool,
    pub kind: TargetKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutError {
    InvalidName,
    InvalidTarget,
    UnsupportedTarget,
    TooLong,
}

pub fn validate_target(path: &[u8], kind: TargetKind) -> Result<(), ShortcutError> {
    if path.is_empty()
        || path.len() >= MAX_SHORTCUT_PATH
        || path.contains(&0)
        || !path.starts_with(b"/")
        || path.contains(&b'\n')
        || path.split(|byte| *byte == b'/').any(|part| part == b"..")
    {
        return Err(ShortcutError::InvalidTarget);
    }
    match kind {
        TargetKind::SunApp if !path.ends_with(b".sunapp") => Err(ShortcutError::UnsupportedTarget),
        TargetKind::Executable if path.ends_with(b".sunapp") => {
            Err(ShortcutError::UnsupportedTarget)
        }
        _ => Ok(()),
    }
}

pub fn render(shortcut: Shortcut<'_>, out: &mut [u8]) -> Result<usize, ShortcutError> {
    if shortcut.name.is_empty()
        || shortcut.name.len() > MAX_SHORTCUT_NAME
        || shortcut
            .name
            .iter()
            .any(|byte| byte.is_ascii_control() || matches!(*byte, b'=' | b'\n'))
    {
        return Err(ShortcutError::InvalidName);
    }
    validate_target(shortcut.target, shortcut.kind)?;
    let mut writer = Writer { out, len: 0 };
    writer.line(b"[Desktop Entry]\n")?;
    writer.line(b"Type=Application\n")?;
    writer.key_value(b"Name=", shortcut.name)?;
    writer.key_value(b"Exec=sun-open ", shortcut.target)?;
    if let Some(icon) = shortcut.icon {
        writer.key_value(b"Icon=", icon)?;
    }
    writer.line(if shortcut.terminal {
        b"Terminal=true\n"
    } else {
        b"Terminal=false\n"
    })?;
    if let Some(app_id) = shortcut.app_id {
        writer.key_value(b"X-Sunlight-AppId=", app_id)?;
    }
    Ok(writer.len)
}

struct Writer<'a> {
    out: &'a mut [u8],
    len: usize,
}

impl Writer<'_> {
    fn line(&mut self, value: &[u8]) -> Result<(), ShortcutError> {
        if self.len + value.len() > self.out.len() {
            return Err(ShortcutError::TooLong);
        }
        self.out[self.len..self.len + value.len()].copy_from_slice(value);
        self.len += value.len();
        Ok(())
    }

    fn key_value(&mut self, key: &[u8], value: &[u8]) -> Result<(), ShortcutError> {
        self.line(key)?;
        self.line(value)?;
        self.line(b"\n")
    }
}

pub fn parse(data: &[u8]) -> Result<desktop_entry::Entry<'_>, desktop_entry::ParseError> {
    desktop_entry::parse(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_a_non_authorizing_shortcut() {
        let mut output = [0; 512];
        let length = render(
            Shortcut {
                name: b"Calculator",
                app_id: Some(b"org.example.calculator"),
                target: b"/home/user/Applications/Calculator.sunapp",
                icon: Some(b"calculator"),
                terminal: false,
                kind: TargetKind::SunApp,
            },
            &mut output,
        )
        .unwrap();
        let parsed = parse(&output[..length]).unwrap();
        assert_eq!(parsed.app_id, Some(b"org.example.calculator".as_slice()));
        assert_eq!(
            parsed.exec,
            b"sun-open /home/user/Applications/Calculator.sunapp"
        );
    }

    #[test]
    fn rejects_relative_or_traversing_targets() {
        assert_eq!(
            validate_target(b"Calculator.sunapp", TargetKind::SunApp),
            Err(ShortcutError::InvalidTarget)
        );
        assert_eq!(
            validate_target(b"/tmp/../Calculator.sunapp", TargetKind::SunApp),
            Err(ShortcutError::InvalidTarget)
        );
    }
}
