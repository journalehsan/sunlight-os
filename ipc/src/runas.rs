//! Wire identifiers for the bounded native RunAs command route.

pub const AUTHORIZE: u64 = 0xC206;
pub const SPAWN_EXTENSION: u64 = 0x5255_4e41_535f_3031;
pub const LOGIN_LIMIT: usize = 32;
pub const ORDINARY_MIN: u32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Command {
    Id = 1,
    Cat,
    Cp,
    Mkdir,
    Rmdir,
}

impl Command {
    const ALL: [Self; 5] = [Self::Id, Self::Cat, Self::Cp, Self::Mkdir, Self::Rmdir];

    pub fn from_raw(raw: u64) -> Option<Self> {
        Self::ALL.into_iter().find(|command| *command as u64 == raw)
    }

    pub fn from_path(path: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| path == command.path())
    }

    pub fn path(self) -> &'static str {
        match self {
            Self::Id => "/bin/id",
            Self::Cat => "/bin/cat",
            Self::Cp => "/bin/cp",
            Self::Mkdir => "/bin/mkdir",
            Self::Rmdir => "/bin/rmdir",
        }
    }

    pub fn accepts(self, count: usize, operands: impl Iterator<Item = impl AsRef<[u8]>>) -> bool {
        let expected = match self {
            Self::Id => 0,
            Self::Cat | Self::Mkdir | Self::Rmdir => 1,
            Self::Cp => 2,
        };
        count == expected
            && operands.into_iter().all(|operand| {
                let path = operand.as_ref();
                path.len() > 1 && path.len() < 256 && path[0] == b'/'
            })
    }
}
