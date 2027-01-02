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

    #[test]
    fn concurrent_child_completions_are_consumed_once() {
        extern crate std;
        use std::sync::{Barrier, Mutex};
        use std::thread;
        // The mutex models scheduler serialization. The workers race to
        // complete each round. Neither completion can erase its sibling.
        let barrier = Barrier::new(3);
        let rows = Mutex::new([None, None]);
        thread::scope(|scope| {
            for slot in 0..2 {
                let barrier = &barrier;
                let rows = &rows;
                scope.spawn(move || {
                    for _ in 0..1000 {
                        barrier.wait();
                        rows.lock().unwrap()[slot] = Some(41 + slot as i32);
                        barrier.wait();
                    }
                });
            }
            for _ in 0..1000 {
                barrier.wait();
                barrier.wait();
                let mut ready = rows.lock().unwrap();
                for slot in 0..2 {
                    assert_eq!(
                        select(ready.iter().copied().enumerate(), false),
                        Decision::Reap(slot, (41 + slot as i32) << 8)
                    );
                    ready[slot] = None;
                }
            }
        });
    }
}
