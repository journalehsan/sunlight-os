//! Diagnostics only. Each successful heap transition runs under the existing
//! heap lock. Index by requested size, never by address or inferred owner.
#[derive(Copy, Clone)]
pub struct Balance {
    pub sequence: u64,
    pub allocations: u64,
    pub frees: u64,
    pub failures: u64,
    pub requested: usize,
    pub blocks: usize,
    pub invalid: bool,
    // Exact small requests, including combinations below 512. The last
    // slot is an explicit aggregate of all larger requests.
    pub live: [u32; 514],
}

impl Balance {
    pub const EMPTY: Self = Self {
        sequence: 0,
        allocations: 0,
        frees: 0,
        failures: 0,
        requested: 0,
        blocks: 0,
        invalid: false,
        live: [0; 514],
    };

    pub fn record(&mut self, size: usize, allocating: bool, success: bool) {
        if self.invalid || self.sequence == u64::MAX {
            self.invalid = true;
            return;
        }
        self.sequence += 1;
        if !success {
            self.failures += 1;
            return;
        }
        let count = &mut self.live[size.min(513)];
        if allocating {
            if let (Some(bytes), Some(n)) = (self.requested.checked_add(size), count.checked_add(1))
            {
                self.requested = bytes;
                self.blocks += 1;
                self.allocations += 1;
                *count = n;
                return;
            }
        } else if self.requested >= size && *count > 0 {
            self.requested -= size;
            self.blocks -= 1;
            self.frees += 1;
            *count -= 1;
            return;
        }
        self.invalid = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_layouts_and_refusal() {
        let mut b = Balance::EMPTY;
        for _ in 0..1250 {
            let sizes = [1, 15, 16, 32, 64, 128, 256, 32768];
            for size in sizes {
                b.record(size, true, true);
            }
            b.record(512, true, false);
            assert_eq!(b.requested, 32768 + 512);
            assert_eq!(b.live[513], 1);
            for size in sizes.into_iter().rev() {
                b.record(size, false, true);
            }
            assert_eq!((b.requested, b.blocks, b.invalid), (0, 0, false));
            assert_eq!(b.live, [0; 514]);
        }
        assert_eq!(
            (b.allocations, b.frees, b.failures, b.sequence),
            (10000, 10000, 1250, 21250)
        );
        assert_eq!(core::mem::size_of::<Balance>(), 2112);
    }
    #[test]
    fn invalid_is_sticky() {
        for mut b in [
            Balance::EMPTY,
            Balance {
                sequence: u64::MAX,
                ..Balance::EMPTY
            },
            Balance {
                requested: usize::MAX,
                ..Balance::EMPTY
            },
        ] {
            b.record(1, b.sequence != 0 || b.requested != 0, true);
            assert!(b.invalid);
            b.record(8, true, true);
            assert_eq!(b.blocks, 0);
        }
    }
}
