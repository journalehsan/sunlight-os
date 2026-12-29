//! One immutable, letterboxed RGB565 sample per track. No encoded input,
//! file authority or URL crosses the bus.
use super::*;
pub const SIDE: usize = 24;
pub(super) const WORDS: usize = SIDE * SIDE / 4;
#[derive(Clone)]
pub struct Thumbnail(pub(super) [u64; WORDS]);

impl Thumbnail {
    pub fn sample(w: usize, h: usize, pixel: impl Fn(usize, usize) -> u32) -> Self {
        let mut out = Self([0; WORDS]);
        let scale = w.max(h);
        if scale == 0 || w.min(h) == 0 {
            return out;
        }
        let width = (w * SIDE / scale).max(1);
        let height = (h * SIDE / scale).max(1);
        for y in 0..height {
            for x in 0..width {
                let p = pixel(x * w / width, y * h / height);
                let rgb = (p >> 8 & 0xf800) | (p >> 5 & 0x7e0) | (p >> 3 & 31);
                let i = (y + (SIDE - height) / 2) * SIDE + x + (SIDE - width) / 2;
                out.0[i / 4] |= (rgb as u64) << (16 * (i % 4));
            }
        }
        out
    }
    pub fn pixels(&self) -> impl Iterator<Item = u32> + '_ {
        (0..SIDE * SIDE).map(|i| {
            let p = (self.0[i / 4] >> (16 * (i % 4))) as u32;
            0xff000000 | ((p & 0xf800) << 8) | ((p & 0x7e0) << 5) | ((p & 31) << 3)
        })
    }
}
impl<T: Transport> Client<T> {
    pub fn thumbnail(&mut self, h: Handle) -> Result<Thumbnail> {
        let mut t = Thumbnail([0; WORDS]);
        for (i, chunk) in t.0.chunks_exact_mut(4).enumerate() {
            chunk.copy_from_slice(&self.rpc(ART_READ, [h.id, h.revision, i as u64, 0])?);
        }
        Ok(t)
    }
}
