//! Single output reservation, scoped to a pending IPC caller and service lifetime.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Lease {
    pub service: u64,
    pub sequence: u64,
}

#[derive(Default)]
pub struct Reservation {
    generation: u64,
    sequence: u64,
    lease: Option<Lease>,
    retiring: bool,
}

impl Reservation {
    pub fn acquire(&mut self, generation: u64, service: u64) -> Option<Lease> {
        if self.generation != 0 || generation == 0 || service == 0 {
            return None;
        }
        self.sequence = self.sequence.checked_add(1)?;
        let lease = Lease {
            service,
            sequence: self.sequence,
        };
        self.lease = Some(lease);
        self.generation = generation;
        Some(lease)
    }

    pub fn legacy(&mut self, generation: u64) {
        debug_assert_eq!(self.generation, 0);
        self.generation = generation;
    }

    pub fn permits(&self, generation: u64, lease: Option<Lease>) -> bool {
        generation != 0 && !self.retiring && self.generation == generation && self.lease == lease
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn retire(&mut self) {
        self.retiring = true;
    }

    pub fn settle(&mut self, dma_pending: bool) -> bool {
        if !self.retiring || dma_pending {
            return false;
        }
        self.generation = 0;
        self.lease = None;
        self.retiring = false;
        true
    }
}

#[test]
fn leases_exclude_replays_and_wait_for_dma() {
    let mut slot = Reservation::default();
    assert!(slot.acquire(0, 3).is_none());
    let first = slot.acquire(7, 3);
    assert!(first.is_some());
    assert!(slot.permits(7, first));
    assert!(!slot.permits(8, first));
    assert!(!slot.permits(7, None));
    assert!(slot.acquire(8, 3).is_none());
    slot.retire();
    assert!(!slot.permits(7, first));
    assert!(!slot.settle(true));
    assert!(slot.acquire(7, 3).is_none());
    assert!(slot.settle(false));
    let second = slot.acquire(7, 3);
    assert!(slot.permits(7, second));
    assert!(!slot.permits(7, first));
    let mut restarted = Reservation::default();
    restarted.acquire(7, 4).unwrap();
    assert!(!restarted.permits(7, first));
    slot.retire();
    assert!(slot.settle(false));
    slot.legacy(9);
    assert!(slot.permits(9, None));
    assert!(!slot.permits(9, second));
    assert!(slot.acquire(7, 3).is_none());
}
