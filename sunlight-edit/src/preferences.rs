use super::*;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Preferences {
    /// Zero follows the toolkit theme, 1..=12 select a fixed palette.
    pub scheme: usize,
    pub disabled: bool,
}

impl Preferences {
    fn decode(bytes: &[u8]) -> Option<Self> {
        match *bytes {
            [1, scheme, disabled @ 0..=1] if scheme as usize <= SCHEMES.len() => Some(Self {
                scheme: scheme as usize,
                disabled: disabled != 0,
            }),
            _ => None,
        }
    }

    pub fn load() -> Self {
        read("", Self::decode).unwrap_or_default()
    }

    pub fn save(self) -> bool {
        write("", &[1, self.scheme as u8, self.disabled as u8])
    }
}

fn key(path: &str) -> String {
    alloc::format!("account:{}:edit:{}", libc::getuid(), path)
}

fn read<T>(path: &str, decode: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
    if cfg!(test) {
        return None;
    }
    let mut buf = [0; 4];
    let len = sunlight_ipc::notification_kv_get_into(&key(path), &mut buf)?;
    decode(buf.get(..len)?)
}

fn write(path: &str, bytes: &[u8]) -> bool {
    cfg!(test) || sunlight_ipc::notification_kv_put(&key(path), bytes)
}

impl Document {
    pub fn restore_language(&mut self) {
        self.language = self.user_path.and_then(|path| {
            read(path.as_str(), |bytes| match *bytes {
                [1, id] => LANGUAGES.get((id as usize).checked_sub(1)?).map(|p| p.0),
                _ => None,
            })
        });
    }

    pub fn save_language(&self) -> bool {
        self.user_path
            .is_none_or(|p| write(p.as_str(), &[1, self.language_index() as u8]))
    }

    pub fn language_index(&self) -> usize {
        LANGUAGES
            .iter()
            .position(|p| Some(p.0) == self.language)
            .map_or(0, |i| i + 1)
    }
}

#[test]
fn validate_preferences() {
    assert_eq!(
        Preferences::decode(&[1, 12, 1]),
        Some(Preferences {
            scheme: 12,
            disabled: true
        })
    );
    for bytes in [
        &[0, 1, 1][..],
        &[1, 13, 1],
        &[1, 1, 2],
        &[1, 1],
        &[1, 1, 1, 0],
    ] {
        assert_eq!(Preferences::decode(bytes), None);
    }
}
