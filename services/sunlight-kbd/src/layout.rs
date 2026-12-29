//! Bounded, pointer-free Sunlight keyboard maps generated from XKB.
pub const MAP_BYTES: usize = 5 + 51 * 8 * 3;
pub const MODELS: [Model; 4] = [Model::Generic, Model::Ansi, Model::Iso, Model::Jis];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Model {
    #[default]
    Generic,
    Ansi,
    Iso,
    Jis,
}

impl Model {
    // Always retain unrecognized positions for physical clients.
    pub fn position(self, identity: u8) -> Option<usize> {
        Some(match identity {
            2..=13 => identity - 2,
            16..=27 => identity - 4,
            30..=41 => identity - 6,
            43..=53 => identity - 7,
            57 => 47,
            86 if matches!(self, Self::Generic | Self::Iso) => 48,
            0x73 if matches!(self, Self::Generic | Self::Jis) => 49,
            0x7d if matches!(self, Self::Generic | Self::Jis) => 50,
            _ => return None,
        } as usize)
    }
}

macro_rules! layouts {
    ($($name:literal),*) => {
        pub const BUILTINS: &[(&str, &[u8; MAP_BYTES])] = &[
            $(($name, include_bytes!(concat!("../layouts/", $name, ".skm")))),*
        ];
    };
}
layouts!("us", "gb", "de", "fr", "ir", "ara", "ru", "dvorak", "colemak");

fn scalar(bytes: &[u8]) -> Option<char> {
    char::from_u32(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0]))
}

pub fn validate(data: &[u8]) -> Option<&[u8; MAP_BYTES]> {
    let map: &[u8; MAP_BYTES] = data.try_into().ok()?;
    (&map[..4] == b"SKM1"
        && map[4] <= 1
        && map[5..]
            .chunks_exact(3)
            .all(|b| scalar(b).is_some_and(|c| c == '\0' || !c.is_control())))
    .then_some(map)
}

pub(crate) fn lookup(map: &[u8; MAP_BYTES], model: Model, key: u8, level: u8) -> Option<char> {
    let offset = 5 + (model.position(key)? * 8 + level as usize) * 3;
    scalar(&map[offset..]).filter(|c| *c != '\0')
}
