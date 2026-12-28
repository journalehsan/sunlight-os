//! Strict, shell-free parsing for the SunlightOS `.desktop` subset.

pub const MAX_DESKTOP_BYTES: usize = 16 * 1024;
pub const MAX_EXEC_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub name: Option<&'a [u8]>,
    pub app_id: Option<&'a [u8]>,
    pub exec: &'a [u8],
    pub icon: Option<&'a [u8]>,
    pub path: Option<&'a [u8]>,
    pub terminal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    TooLarge,
    InvalidUtf8,
    MissingHeader,
    UnsupportedType,
    DuplicateKey,
    MissingExec,
    InvalidValue,
    UnsupportedFieldCode,
}

pub fn parse(data: &[u8]) -> Result<Entry<'_>, ParseError> {
    if data.is_empty() || data.len() > MAX_DESKTOP_BYTES || data.contains(&0) {
        return Err(ParseError::TooLarge);
    }
    core::str::from_utf8(data).map_err(|_| ParseError::InvalidUtf8)?;
    let mut header = false;
    let mut type_seen = false;
    let mut name = None;
    let mut app_id = None;
    let mut exec = None;
    let mut icon = None;
    let mut path = None;
    let mut terminal = false;
    let mut terminal_seen = false;
    for raw in data.split(|byte| *byte == b'\n') {
        let line = trim(raw);
        if line.is_empty() || line.starts_with(b"#") {
            continue;
        }
        if line == b"[Desktop Entry]" {
            if header {
                return Err(ParseError::DuplicateKey);
            }
            header = true;
            continue;
        }
        if !header {
            return Err(ParseError::MissingHeader);
        }
        let Some(separator) = line.iter().position(|byte| *byte == b'=') else {
            return Err(ParseError::InvalidValue);
        };
        let key = &line[..separator];
        let value = &line[separator + 1..];
        let value = trim(value);
        match key {
            b"Type" => {
                if type_seen {
                    return Err(ParseError::DuplicateKey);
                }
                type_seen = true;
                if value != b"Application" {
                    return Err(ParseError::UnsupportedType);
                }
            }
            b"Name" => set_once(&mut name, value)?,
            b"Exec" => set_once(&mut exec, value)?,
            b"Icon" => set_once(&mut icon, value)?,
            b"Path" => set_once(&mut path, value)?,
            b"Terminal" => {
                if terminal_seen || !matches!(value, b"true" | b"false") {
                    return Err(ParseError::InvalidValue);
                }
                terminal_seen = true;
                terminal = value == b"true";
            }
            b"X-Sunlight-AppId" => set_once(&mut app_id, value)?,
            b"Categories" | b"Comment" | b"NoDisplay" | b"Hidden" => {}
            _ => return Err(ParseError::InvalidValue),
        }
    }
    if !header {
        return Err(ParseError::MissingHeader);
    }
    if !type_seen {
        return Err(ParseError::UnsupportedType);
    }
    let exec = exec.ok_or(ParseError::MissingExec)?;
    if exec.is_empty() || exec.len() > MAX_EXEC_BYTES {
        return Err(ParseError::InvalidValue);
    }
    reject_field_codes(exec)?;
    Ok(Entry {
        name,
        app_id,
        exec,
        icon,
        path,
        terminal,
    })
}

fn set_once<'a>(slot: &mut Option<&'a [u8]>, value: &'a [u8]) -> Result<(), ParseError> {
    if slot.replace(value).is_some()
        || value.is_empty()
        || value.iter().any(|byte| byte.is_ascii_control())
    {
        return Err(ParseError::DuplicateKey);
    }
    Ok(())
}

fn reject_field_codes(value: &[u8]) -> Result<(), ParseError> {
    if value
        .iter()
        .any(|byte| matches!(byte, b'\'' | b'"' | b';' | b'|' | b'&' | b'$' | b'`'))
    {
        return Err(ParseError::InvalidValue);
    }
    let command = value
        .split(|byte| byte.is_ascii_whitespace())
        .next()
        .unwrap_or_default();
    if matches!(
        command,
        b"sh" | b"/bin/sh" | b"bash" | b"/bin/bash" | b"sshl" | b"/bin/sshl"
    ) {
        return Err(ParseError::InvalidValue);
    }
    let mut index = 0;
    while index < value.len() {
        if value[index] == b'%' {
            if index + 1 >= value.len() || !matches!(value[index + 1], b'%') {
                return Err(ParseError::UnsupportedFieldCode);
            }
            index += 2;
        } else {
            index += 1;
        }
    }
    Ok(())
}

fn trim(mut value: &[u8]) -> &[u8] {
    while value.first().is_some_and(|byte| byte.is_ascii_whitespace()) {
        value = &value[1..];
    }
    while value
        .last()
        .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b'\r')
    {
        value = &value[..value.len() - 1];
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sunlight_application_subset() {
        let entry = parse(
            br#"[Desktop Entry]
Type=Application
Name=Calculator
Exec=sun-open /Applications/Calculator.sunapp
Icon=calculator
Terminal=false
X-Sunlight-AppId=org.example.calculator
"#,
        )
        .unwrap();
        assert_eq!(entry.name, Some(b"Calculator".as_slice()));
        assert_eq!(entry.app_id, Some(b"org.example.calculator".as_slice()));
        assert!(!entry.terminal);
    }

    #[test]
    fn rejects_shell_injection_and_field_codes() {
        assert_eq!(
            parse(b"[Desktop Entry]\nType=Application\nExec=sh -c 'echo bad'\n"),
            Err(ParseError::InvalidValue)
        );
        assert_eq!(
            parse(b"[Desktop Entry]\nType=Application\nExec=sun-open %f\n"),
            Err(ParseError::UnsupportedFieldCode)
        );
    }
}
