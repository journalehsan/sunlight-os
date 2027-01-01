//! One pinned GNU interpreter profile. Recognition confers no file authority.
use super::{DynamicImage, ElfError};

pub const INTERP: &[u8] = b"/lib64/ld-linux-x86-64.so.2";
pub const SIBLING: &str = "ld-linux-x86-64.so.2";
pub const SIZE: usize = 263_152;
// glibc 2.44+r95+ga19add984c22-1 x86_64
pub const SHA256: [u8; 32] = [
    0x2d, 0xcb, 0x0d, 0x5e, 0x2c, 0x38, 0x09, 0xaf, 0x1b, 0x4d, 0xc9, 0xed, 0x31, 0x1d, 0x67, 0xd6,
    0xd6, 0x54, 0x1a, 0xce, 0x25, 0x19, 0xb3, 0x64, 0x34, 0x79, 0x7d, 0x2f, 0x20, 0xc1, 0x4c, 0xb5,
];

/// Only a manifest preflight. Never use this to select a process personality.
pub fn pie_header(bytes: &[u8]) -> bool {
    bytes.len() >= 64
        && bytes.starts_with(b"\x7fELF\x02\x01\x01")
        && matches!(bytes[7], 0 | 3)
        && bytes[8..16] == [0; 8]
        && bytes[16..24] == [3, 0, 62, 0, 1, 0, 0, 0]
        && bytes[52..56] == [64, 0, 56, 0]
}

/// Restrict this profile to direct program siblings. VFS independently
/// authorizes both opens against the caller's root and credentials.
pub fn program_directory(path: &str) -> Option<&str> {
    let (parent, name) = path.rsplit_once('/')?;
    let bundle = parent.strip_suffix("/Program")?;
    let (root, leaf) = bundle.rsplit_once('/')?;
    let component = |s: &str| {
        !s.is_empty()
            && !s.starts_with('.')
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
    };
    if !component(name) || !component(leaf.strip_suffix(".sunapp")?) {
        return None;
    }
    if root == "/Applications"
        || root
            .strip_prefix("/home/")?
            .strip_suffix("/Applications")
            .is_some_and(component)
    {
        Some(parent)
    } else {
        None
    }
}

pub fn application(bytes: &[u8]) -> Result<DynamicImage<'_>, ElfError> {
    if !pie_header(bytes) {
        return Err(ElfError::InvalidDynamicHeader);
    }
    let image = DynamicImage::parse_bundle_image(bytes)?;
    if image.interpreter != Some(INTERP) || !super::has_dynamic_section(bytes, &image.header) {
        return Err(ElfError::InvalidInterpreter);
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_runtime_to_bundle_siblings() {
        for root in ["/Applications", "/home/user/Applications"] {
            let path = std::format!("{root}/App.sunapp/Program/main");
            assert_eq!(program_directory(&path), path.rsplit_once('/').map(|x| x.0));
        }
        for path in [
            "/tmp/main",
            "/home/../Applications/A.sunapp/Program/x",
            "/Applications/A.sunapp/Program/../x",
            "/Applications/A.sunapp/Program/.",
        ] {
            assert!(program_directory(path).is_none());
        }
    }

    #[test]
    fn gnu_requires_dynamic_pie_and_exact_interpreter() {
        let mut b = [0u8; 256];
        b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        b[16..24].copy_from_slice(&[3, 0, 62, 0, 1, 0, 0, 0]);
        b[32] = 64;
        b[52..57].copy_from_slice(&[64, 0, 56, 0, 2]);
        b[64] = 3;
        b[72] = 192;
        b[96] = INTERP.len() as u8 + 1;
        b[192..192 + INTERP.len()].copy_from_slice(INTERP);
        assert!(application(&b).is_err());
        b[120] = 2;
        assert!(application(&b).is_ok());
        assert_eq!(crate::classify_personality(&b), crate::Personality::Native);
        b[7] = 3;
        assert!(application(&b).is_ok());
        b[192] = b'.';
        assert!(application(&b).is_err());
        b[16] = 2;
        assert!(!pie_header(&b));
    }
}
