#[derive(Clone, Copy)]
pub struct Layout {
    pub width: u16,
    pub height: u16,
    pub split: u16,
}
impl Layout {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            split: if width >= 96 {
                (u32::from(width) * 41 / 100) as u16
            } else {
                0
            },
        }
    }
}

pub fn columns(
    width: u16,
    margin: u16,
    tail: u16,
    widths: impl Iterator<Item = u16>,
) -> (usize, u16) {
    let mut available = width.saturating_sub(margin);
    let mut count = 0;
    for cells in widths {
        if u32::from(cells) + 1 + u32::from(tail) > u32::from(available) {
            break;
        }
        available -= cells + 1;
        count += 1;
    }
    let extra = available
        .saturating_sub(tail.saturating_mul(2))
        .checked_div(count)
        .unwrap_or(0);
    (usize::from(count), 1 + extra.min(9))
}
