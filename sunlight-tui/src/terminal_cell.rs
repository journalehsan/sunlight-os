/// A terminal cell with character and pre-resolved RGB colors.
#[derive(Clone, Copy, Debug)]
pub struct TermCell {
    pub ch: char,
    pub fg: u32, // RGB color
    pub bg: u32, // RGB color
}

pub fn paint_terminal_symbol(
    ch: char,
    width: u32,
    height: u32,
    mut fill: impl FnMut(u32, u32, u32, u32),
) -> bool {
    let mid_x = width / 2;
    let mid_y = height / 2;
    let arms = match ch {
        '─' => 3,
        '│' => 12,
        '┌' | '╭' => 10,
        '┐' | '╮' => 9,
        '└' | '╰' => 6,
        '┘' | '╯' => 5,
        '├' => 14,
        '┤' => 13,
        '┬' => 11,
        '┴' => 7,
        '┼' => 15,
        _ => 0,
    };
    if arms != 0 {
        if arms & 1 != 0 {
            fill(0, mid_y, mid_x + 1, 1);
        }
        if arms & 2 != 0 {
            fill(mid_x, mid_y, width - mid_x, 1);
        }
        if arms & 4 != 0 {
            fill(mid_x, 0, 1, mid_y + 1);
        }
        if arms & 8 != 0 {
            fill(mid_x, mid_y, 1, height - mid_y);
        }
        return true;
    }
    match ch {
        '⠀'..='⣿' => {
            let dots = ch as u32 - 0x2800;
            for (bit, (col, row)) in [
                (0, 0),
                (0, 1),
                (0, 2),
                (1, 0),
                (1, 1),
                (1, 2),
                (0, 3),
                (1, 3),
            ]
            .into_iter()
            .enumerate()
            {
                if dots & (1 << bit) != 0 {
                    let dot_w = (width / 4).max(1);
                    let dot_h = (height / 8).max(1);
                    fill(
                        (2 * col + 1) * width / 4 - dot_w / 2,
                        (2 * row + 1) * height / 8 - dot_h / 2,
                        dot_w,
                        dot_h,
                    );
                }
            }
        }
        '▀' | '▄' | '█' | '▌' | '▐' | '▖'..='▟' => {
            let mask = match ch {
                '▀' => 3,
                '▄' => 12,
                '█' => 15,
                '▌' => 5,
                '▐' => 10,
                '▖' => 4,
                '▗' => 8,
                '▘' => 1,
                '▙' => 13,
                '▚' => 9,
                '▛' => 7,
                '▜' => 11,
                '▝' => 2,
                '▞' => 6,
                '▟' => 14,
                _ => unreachable!(),
            };
            for (bit, (left, top, w, h)) in [
                (0, 0, mid_x, mid_y),
                (mid_x, 0, width - mid_x, mid_y),
                (0, mid_y, mid_x, height - mid_y),
                (mid_x, mid_y, width - mid_x, height - mid_y),
            ]
            .into_iter()
            .enumerate()
            {
                if mask & (1 << bit) != 0 {
                    fill(left, top, w, h);
                }
            }
        }
        '■' => {
            let side = width.min(height).saturating_sub(2).max(1);
            fill((width - side) / 2, (height - side) / 2, side, side);
        }
        '▲' | '▼' => {
            let radius = width.saturating_sub(1).min(height.saturating_sub(1)) / 2;
            let top = (height - radius - 1) / 2;
            for row in 0..=radius {
                let inset = if ch == '▲' { row } else { radius - row };
                fill(mid_x - inset, top + row, 2 * inset + 1, 1);
            }
        }
        '╎' => {
            fill(mid_x, height / 8, 1, height / 4);
            fill(mid_x, height * 5 / 8, 1, height / 4);
        }
        '░'..='▓' => {
            let density = ch as u32 - '░' as u32 + 1;
            for row in 0..height {
                for col in 0..width {
                    if (col + (row % 2) * 2) % 4 < density {
                        fill(col, row, 1, 1);
                    }
                }
            }
        }
        _ => return false,
    }
    true
}
