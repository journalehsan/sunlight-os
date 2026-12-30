/// Native terminal geometry contract and PTY wire representation.
///
/// Columns/rows describe fully drawable cells. Pixel dimensions describe the
/// exact terminal grid viewport (not compositor chrome) when known; zero means
/// unspecified. The packed form matches the PTY protocol word and Linux's four
/// `u16` winsize fields without exposing either ABI's structure directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalWinsize {
    pub columns: u16,
    pub rows: u16,
    pub pixel_width: u16,
    pub pixel_height: u16,
}

impl TerminalWinsize {
    pub const MAX_COLUMNS: u16 = 512;
    pub const MAX_ROWS: u16 = 256;
    pub const MAX_PIXELS: u16 = 16_384;

    pub const fn new(columns: u16, rows: u16, pixel_width: u16, pixel_height: u16) -> Self {
        Self {
            columns,
            rows,
            pixel_width,
            pixel_height,
        }
    }

    pub const fn is_valid(self) -> bool {
        self.columns != 0
            && self.rows != 0
            && self.columns <= Self::MAX_COLUMNS
            && self.rows <= Self::MAX_ROWS
            && self.pixel_width <= Self::MAX_PIXELS
            && self.pixel_height <= Self::MAX_PIXELS
    }

    pub const fn to_wire(self) -> u64 {
        self.columns as u64
            | ((self.rows as u64) << 16)
            | ((self.pixel_width as u64) << 32)
            | ((self.pixel_height as u64) << 48)
    }

    pub const fn from_wire(word: u64) -> Option<Self> {
        let size = Self {
            columns: word as u16,
            rows: (word >> 16) as u16,
            pixel_width: (word >> 32) as u16,
            pixel_height: (word >> 48) as u16,
        };
        if size.is_valid() {
            Some(size)
        } else {
            None
        }
    }
}
