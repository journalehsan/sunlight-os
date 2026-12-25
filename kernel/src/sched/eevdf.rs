//! Fixed-request EEVDF for the local fair queue. All virtual coordinates use
//! nice-zero nanoseconds. The existing scheduler lock owns this state.

pub(crate) const SLICE_TICKS: u32 = 2;
const BASE_WEIGHT: u64 = 1024;
const WEIGHTS: [u64; 21] = [
    9548, 7620, 6100, 4904, 3906, 3121, 2501, 1991, 1586, 1277, 1024, 820, 655, 526, 423, 335, 272,
    215, 172, 137, 110,
];

pub(super) fn selected(cmdline: &str) -> bool {
    let mut options = cmdline
        .split_ascii_whitespace()
        .filter(|word| *word == "scheduler" || word.starts_with("scheduler="));
    !matches!(
        (options.next(), options.next()),
        (Some("scheduler=rr"), None)
    )
}

pub(crate) fn weight(nice: i8) -> u64 {
    WEIGHTS[(nice.clamp(-10, 10) + 10) as usize]
}

fn scaled(ns: u64, weight: u64) -> u64 {
    if weight == BASE_WEIGHT {
        return ns;
    }
    if let Some(numerator) = ns.checked_mul(BASE_WEIGHT) {
        return numerator / weight;
    }
    ((u128::from(ns) * u128::from(BASE_WEIGHT) / u128::from(weight)).min(u128::from(u64::MAX)))
        as u64
}

pub(crate) struct Entity {
    pub(super) vruntime: u64,
    pub(super) candidate: bool,
    cpu: usize,
    dispatch_weight: u64,
    carried_ns: u64,
}

impl Entity {
    pub(crate) const fn new() -> Self {
        Self {
            vruntime: 0,
            candidate: false,
            cpu: usize::MAX,
            dispatch_weight: BASE_WEIGHT,
            carried_ns: 0,
        }
    }

    pub(super) fn place(&mut self, cpu: usize, floors: &[u64], request_ns: u64, weight: u64) {
        let floor = floors[cpu];
        if self.cpu == cpu && self.vruntime >= floor {
            return;
        }
        let limit = scaled(request_ns.saturating_mul(2), weight);
        if let Some(&previous) = floors.get(self.cpu) {
            if self.cpu != cpu {
                let offset = i128::from(self.vruntime) - i128::from(previous);
                self.vruntime = if offset >= 0 {
                    floor.saturating_add((offset as u64).min(limit))
                } else {
                    floor.saturating_sub((-offset as u64).min(limit))
                };
            }
            self.vruntime = self.vruntime.max(floor.saturating_sub(limit));
        } else {
            self.vruntime = floor;
        }
        self.cpu = cpu;
    }

    pub(super) fn deadline(&self, remaining_ns: u64, weight: u64) -> u64 {
        self.vruntime.saturating_add(scaled(remaining_ns, weight))
    }

    pub(super) fn start(&mut self, weight: u64, carried_ns: u64) {
        self.dispatch_weight = weight;
        self.carried_ns = carried_ns;
    }

    pub(super) fn charge(&mut self, service_ns: u64) {
        self.vruntime = self.vruntime.saturating_add(scaled(
            service_ns.saturating_sub(self.carried_ns),
            self.dispatch_weight,
        ));
    }
}

#[derive(Default)]
pub(super) struct Clock {
    weighted_runtime: u128,
    weight: u64,
}

impl Clock {
    pub(super) fn include(&mut self, vruntime: u64, weight: u64) {
        self.weighted_runtime += u128::from(vruntime) * u128::from(weight);
        self.weight += weight;
    }

    pub(super) fn virtual_time(&self) -> Option<u64> {
        (self.weight != 0).then(|| (self.weighted_runtime / u128::from(self.weight)) as u64)
    }
}
