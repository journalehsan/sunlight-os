//! Normal-exit subset of Linux x86-64 wait4. The scheduler serializes
//! selection, status copyout and consumption with exit notification.
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    NoChild,
    Running,
    Park,
    Reap(usize, i32),
}

pub fn select(children: impl Iterator<Item = (usize, Option<i32>)>, nohang: bool) -> Decision {
    let mut result = Decision::NoChild;
    for (slot, code) in children {
        if let Some(code) = code {
            return Decision::Reap(slot, (code & 255) << 8);
        }
        result = if nohang {
            Decision::Running
        } else {
            Decision::Park
        };
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completion_orders_and_retirement() {
        let mut seed = 0x5101u32;
        for i in 0..10000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let code = [0, 1, 42, 127, 255, seed as i32][i % 6];
            let mut rows = [(0, None), (1, None)];
            if i % 2 == 0 {
                assert_eq!(select(rows.into_iter(), false), Decision::Park);
                assert_eq!(select(rows.into_iter(), true), Decision::Running);
            }
            let slot = (seed >> 31) as usize;
            rows[slot].1 = Some(code);
            assert_eq!(
                select(rows.into_iter(), i % 2 == 1),
                Decision::Reap(slot, (code as u8 as i32) * 256)
            );
            assert_eq!(
                select(rows.into_iter().filter(|r| r.0 != slot), true),
                Decision::Running
            );
            assert_eq!(select(core::iter::empty(), false), Decision::NoChild);
        }
    }
}
