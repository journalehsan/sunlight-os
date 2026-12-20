#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    Char(u8),
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Escape,
    Backspace,
    Enter,
    Function(u8),
}

#[derive(Default)]
pub struct Decoder {
    state: u8,
    params: [u8; 12],
    count: usize,
}

impl Decoder {
    pub fn pending(&self) -> bool {
        self.state != 0
    }

    pub fn expire(&mut self) -> Option<Key> {
        let key = (self.state == 1).then_some(Key::Escape);
        self.state = 0;
        key
    }

    pub fn push(&mut self, byte: u8) -> Option<Key> {
        if byte == 27 {
            self.state = 1;
            self.count = 0;
            return None;
        }
        match self.state {
            1 => {
                self.state = match byte {
                    b'[' => 2,
                    b'O' => 3,
                    _ => 0,
                };
                None
            }
            2 | 3 if (0x20..=0x3f).contains(&byte) => {
                if let Some(slot) = self.params.get_mut(self.count) {
                    *slot = byte;
                    self.count += 1;
                } else {
                    self.state = 4;
                }
                None
            }
            2 | 3 => {
                self.state = 0;
                match byte {
                    b'A' => Some(Key::Up),
                    b'B' => Some(Key::Down),
                    b'C' => Some(Key::Right),
                    b'D' => Some(Key::Left),
                    b'H' => Some(Key::Home),
                    b'F' => Some(Key::End),
                    b'P'..=b'S' => Some(Key::Function(byte - b'P' + 1)),
                    b'~' => match self.params[..self.count]
                        .split(|&value| value == b';')
                        .next()?
                    {
                        b"1" | b"7" => Some(Key::Home),
                        b"4" | b"8" => Some(Key::End),
                        b"5" => Some(Key::PageUp),
                        b"6" => Some(Key::PageDown),
                        b"11" => Some(Key::Function(1)),
                        b"13" => Some(Key::Function(3)),
                        b"14" => Some(Key::Function(4)),
                        b"15" => Some(Key::Function(5)),
                        b"17" => Some(Key::Function(6)),
                        _ => None,
                    },
                    _ => None,
                }
            }
            4 => {
                if (0x40..=0x7e).contains(&byte) {
                    self.state = 0;
                }
                None
            }
            _ => match byte {
                8 | 127 => Some(Key::Backspace),
                10 | 13 => Some(Key::Enter),
                3 | 32..=126 => Some(Key::Char(byte)),
                _ => None,
            },
        }
    }
}
