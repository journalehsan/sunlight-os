use super::*;
use alloc::{boxed::Box, collections::VecDeque, sync::Arc};
use core::mem::size_of;
#[derive(Default, Debug, Copy, Clone)]
pub struct Stats {
    pub hits: u64,
    pub misses: u64,
    pub bytes: usize,
}
struct Lru<K, V> {
    items: VecDeque<(K, Arc<V>, usize)>,
    stats: Stats,
    capacity: usize,
}
impl<K, V> Default for Lru<K, V> {
    fn default() -> Self {
        Self::with_capacity(64)
    }
}
impl<K, V> Lru<K, V> {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            items: VecDeque::new(),
            stats: Stats::default(),
            capacity,
        }
    }
    fn get(&mut self, matches: impl Fn(&K) -> bool) -> Option<Arc<V>> {
        if let Some(i) = self.items.iter().rposition(|(k, _, _)| matches(k)) {
            let entry = self.items.remove(i)?;
            let value = entry.1.clone();
            self.items.push_back(entry);
            self.stats.hits += 1;
            Some(value)
        } else {
            self.stats.misses += 1;
            None
        }
    }
    fn insert(&mut self, key: K, value: V, bytes: usize, budget: usize) -> Arc<V> {
        let bytes = bytes + size_of::<V>() + 2 * size_of::<usize>();
        let value = Arc::new(value);
        if bytes <= budget {
            while self.items.len() == self.capacity || self.stats.bytes + bytes > budget {
                self.stats.bytes -= self.items.pop_front().unwrap().2;
            }
            self.items.push_back((key, value.clone(), bytes));
            self.stats.bytes += bytes;
        }
        value
    }
}
pub struct FontCache<'a> {
    faces: Vec<RegisteredFace<'a>>,
    lines: Lru<(Box<str>, u8, usize), Line>,
    masks: Lru<(usize, u16, u8), (Metrics, Vec<u8>)>,
}
impl<'a> FontCache<'a> {
    pub fn new(bytes: &[&'a [u8]]) -> Option<Self> {
        Self::with_mask_capacity(bytes, 64)
    }

    pub fn with_mask_capacity(bytes: &[&'a [u8]], capacity: usize) -> Option<Self> {
        if bytes.is_empty()
            || bytes.len() > 8
            || bytes
                .iter()
                .try_fold(0usize, |n, b| n.checked_add(b.len()))?
                > 16 * 1024 * 1024
        {
            return None;
        }
        Some(Self {
            faces: bytes
                .iter()
                .map(|b| RegisteredFace::load(b))
                .collect::<Option<_>>()?,
            lines: Lru::default(),
            masks: Lru::with_capacity(capacity.clamp(1, 256)),
        })
    }
    pub fn faces(&self) -> &[RegisteredFace<'a>] {
        &self.faces
    }
    pub fn line(&mut self, text: &str, size: u8, first: usize) -> Option<Arc<Line>> {
        if let Some(line) = self
            .lines
            .get(|(t, s, f)| t.as_ref() == text && *s == size && *f == first)
        {
            return Some(line);
        }
        let mut line = layout(text, self.faces.get(first..)?, size)?;
        for g in &mut line.glyphs {
            g.face += first;
        }
        let bytes = text.len()
            + line.emoji.capacity() * size_of::<Emoji>()
            + line.glyphs.capacity() * size_of::<Glyph>()
            + line.spans.capacity() * size_of::<(usize, usize, f32, f32)>()
            + line.carets.capacity() * size_of::<Caret>();
        Some(
            self.lines
                .insert((text.into(), size, first), line, bytes, 128 * 1024),
        )
    }
    pub fn mask(&mut self, face: usize, id: u16, size: u8) -> Option<Arc<(Metrics, Vec<u8>)>> {
        let key = (face, id, size);
        if let Some(mask) = self.masks.get(|k| *k == key) {
            return Some(mask);
        }
        let mask = self.faces.get(face)?.rasterize(id, size)?;
        let bytes = mask.1.capacity();
        Some(self.masks.insert(key, mask, bytes, 128 * 1024))
    }
    pub fn stats(&self) -> (Stats, Stats) {
        (self.lines.stats, self.masks.stats)
    }
}

#[cfg(feature = "rich-label")]
impl FontCache<'static> {
    pub fn desktop() -> Option<Self> {
        let mut cache = Self::new(&[
            include_bytes!("../../../docs/fonts/Inter/static/Inter_18pt-Regular.ttf"),
            include_bytes!("../../../sunlight-clipman/fonts/NotoNaskhArabic-Regular.ttf"),
        ])?;
        cache.faces[0].emoji_fallback = true;
        Some(cache)
    }
}
