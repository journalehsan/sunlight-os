use crate::{Canvas, Color, Rect};

pub struct History<Sample: Copy, const CAP: usize> {
    slots: [(u64, Sample); CAP],
    head: usize,
    len: usize,
}

impl<Sample: Copy, const CAP: usize> History<Sample, CAP> {
    pub const fn new(empty: Sample) -> Self {
        assert!(CAP > 0);
        Self {
            slots: [(0, empty); CAP],
            head: 0,
            len: 0,
        }
    }

    pub fn push(&mut self, time_ns: u64, sample: Sample) {
        if self.len != 0 {
            let last = (self.head + CAP - 1) % CAP;
            match time_ns.cmp(&self.slots[last].0) {
                core::cmp::Ordering::Equal => {
                    self.slots[last].1 = sample;
                    return;
                }
                core::cmp::Ordering::Less => self.len = 0,
                _ => {}
            }
        }
        self.slots[self.head] = (time_ns, sample);
        self.head = (self.head + 1) % CAP;
        self.len = (self.len + 1).min(CAP);
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (u64, &Sample)> {
        (0..self.len).map(move |index| {
            let slot = &self.slots[(self.head + CAP - self.len + index) % CAP];
            (slot.0, &slot.1)
        })
    }
}

pub struct Plot {
    pub bounds: Rect,
    pub end_ns: u64,
    pub duration_ns: u64,
    pub maximum: u64,
}

impl Plot {
    pub fn adaptive(peak: u64) -> u64 {
        peak.max(1024)
            .checked_next_power_of_two()
            .unwrap_or(u64::MAX)
    }

    pub fn grid(&self, canvas: &mut Canvas, columns: u32, rows: u32, color: Color) {
        let rect = self.bounds;
        if rect.w == 0 || rect.h == 0 {
            return;
        }
        for col in 0..=columns.min(rect.w) {
            if columns > 0 {
                canvas.vline(
                    rect.x + ((rect.w - 1) * col / columns) as i32,
                    rect.y,
                    rect.h,
                    color,
                );
            }
        }
        for row in 0..=rows.min(rect.h) {
            if rows > 0 {
                canvas.hline(
                    rect.x,
                    rect.y + ((rect.h - 1) * row / rows) as i32,
                    rect.w,
                    color,
                );
            }
        }
    }

    fn point(&self, stamp: u64, value: u64) -> Option<(i32, i32)> {
        let age = self.end_ns.checked_sub(stamp)?;
        let rect = self.bounds;
        if age > self.duration_ns
            || self.duration_ns == 0
            || self.maximum == 0
            || rect.w < 2
            || rect.h < 2
        {
            return None;
        }
        let offset = u128::from(age) * u128::from(rect.w - 1) / u128::from(self.duration_ns);
        let height =
            u128::from(value.min(self.maximum)) * u128::from(rect.h - 2) / u128::from(self.maximum);
        Some((
            rect.right() - 1 - offset as i32,
            rect.bottom() - 2 - height as i32,
        ))
    }

    pub fn series(
        &self,
        canvas: &mut Canvas,
        samples: impl IntoIterator<Item = (u64, Option<u64>)>,
        line: Color,
        opacity: u8,
    ) {
        let mut previous: Option<(i32, i32)> = None;
        let fill = Color::rgba(line.r(), line.g(), line.b(), opacity);
        for (time, value) in samples {
            let Some((right, top)) = value.and_then(|value| self.point(time, value)) else {
                previous = None;
                continue;
            };
            let (left, start) = previous.unwrap_or((right, top));
            let mut last = start;
            for column in left..=right {
                let current = if left == right {
                    top
                } else {
                    start + (top - start) * (column - left) / (right - left)
                };
                let high = current.min(last);
                let low = current.max(last);
                if opacity != 0 && (column != left || previous.is_none()) {
                    canvas.blend_rect(
                        Rect::new(column, low, 1, (self.bounds.bottom() - low) as u32),
                        fill,
                    );
                }
                canvas.vline(column, high, (low - high + 2) as u32, line);
                last = current;
            }
            previous = Some((right, top));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rollover_duplicate_and_clock_reset() {
        let mut history = History::<_, 3>::new(0);
        assert_eq!(history.iter().count(), 0);
        for stamp in [2, 3, 4, 6, 6] {
            history.push(stamp, stamp);
        }
        assert!(history.iter().map(|row| row.0).eq([3, 4, 6]));
        history.push(1, 4);
        assert!(history.iter().eq([(1, &4)]));
    }

    #[test]
    fn time_scale_clipping_gaps_peaks_and_overlay() {
        let plot = Plot {
            bounds: Rect::new(2, 2, 11, 8),
            end_ns: 100,
            duration_ns: 50,
            maximum: 100,
        };
        assert_eq!(plot.point(49, 0), None);
        assert_eq!(plot.point(75, 200), Some((7, 2)));
        assert_eq!(Plot::adaptive(1025), 2048);
        assert_eq!(Plot::adaptive(u64::MAX), u64::MAX);
        let mut pixels = [0; 16 * 12];
        let mut canvas = Canvas::new(&mut pixels, 16, 16, 12);
        let gold = Color::rgb(240, 190, 24);
        plot.series(
            &mut canvas,
            [(50, Some(0)), (51, Some(100)), (70, None), (100, Some(100))],
            gold,
            64,
        );
        plot.series(&mut canvas, [(100, Some(0))], Color::rgb(0, 200, 0), 0);
        assert_eq!(pixels[2 * 16 + 3], gold.0);
        assert_eq!(pixels[2 * 16 + 12], gold.0);
        assert_ne!(pixels[8 * 16 + 12], gold.0);
        assert!(pixels.chunks(16).all(|row| row[7] == 0 && row[13] == 0));
        assert!(pixels[160..].iter().all(|pixel| *pixel == 0));
    }
}
