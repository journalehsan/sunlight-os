//! Fixed-request EEVDF for the local fair queue. All virtual coordinates use
//! nice-zero nanoseconds. The existing scheduler lock owns this state.

use core::num::NonZeroU64;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Weight(NonZeroU64);

impl Weight {
    pub(crate) const fn get(self) -> u64 {
        self.0.get()
    }

    pub(crate) fn checked(
        raw: u64,
        nice: i8,
        pid: usize,
        cpu: usize,
        queue_depth: usize,
        generation: u64,
        call_path: &'static str,
    ) -> Self {
        let Some(raw) = NonZeroU64::new(raw) else {
            panic!(
                "EEVDF invalid weight=0 nice={} pid={} cpu={} queue_depth={} generation={} call_path={}",
                nice, pid, cpu, queue_depth, generation, call_path
            );
        };
        Self(raw)
    }
}

fn raw_weight(nice: i8) -> (i8, u64) {
    let clamped = nice.clamp(-10, 10);
    (clamped, WEIGHTS[(clamped + 10) as usize])
}

pub(crate) fn weight(nice: i8) -> Weight {
    let (clamped, raw) = raw_weight(nice);
    Weight::checked(raw, clamped, 0, 0, 0, 0, "weight")
}

pub(crate) fn weight_with_context(
    nice: i8,
    context: DispatchContext,
    call_path: &'static str,
) -> Weight {
    let (clamped, raw) = raw_weight(nice);
    Weight::checked(
        raw,
        clamped,
        context.pid,
        context.cpu,
        context.queue_depth,
        context.generation,
        call_path,
    )
}

fn scaled(ns: u64, weight: Weight) -> u64 {
    if weight.get() == BASE_WEIGHT {
        return ns;
    }
    if let Some(numerator) = ns.checked_mul(BASE_WEIGHT) {
        return numerator / weight.get();
    }
    ((u128::from(ns) * u128::from(BASE_WEIGHT) / u128::from(weight.get()))
        .min(u128::from(u64::MAX))) as u64
}

#[derive(Clone, Copy)]
pub(crate) struct DispatchContext {
    pub(crate) nice: i8,
    pub(crate) pid: usize,
    pub(crate) cpu: usize,
    pub(crate) queue_depth: usize,
    pub(crate) generation: u64,
}

impl DispatchContext {
    pub(crate) const fn new(
        nice: i8,
        pid: usize,
        cpu: usize,
        queue_depth: usize,
        generation: u64,
    ) -> Self {
        Self {
            nice,
            pid,
            cpu,
            queue_depth,
            generation,
        }
    }

    const fn empty() -> Self {
        Self::new(0, 0, usize::MAX, 0, 0)
    }
}

pub(crate) struct Entity {
    pub(super) vruntime: u64,
    pub(super) candidate: bool,
    cpu: usize,
    dispatch_weight: u64,
    carried_ns: u64,
    dispatch_context: DispatchContext,
}

impl Entity {
    pub(crate) const fn new() -> Self {
        Self {
            vruntime: 0,
            candidate: false,
            cpu: usize::MAX,
            dispatch_weight: BASE_WEIGHT,
            carried_ns: 0,
            dispatch_context: DispatchContext::empty(),
        }
    }

    pub(super) fn place(&mut self, cpu: usize, floors: &[u64], request_ns: u64, weight: Weight) {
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

    pub(super) fn deadline(&self, remaining_ns: u64, weight: Weight) -> u64 {
        self.vruntime.saturating_add(scaled(remaining_ns, weight))
    }

    pub(super) fn start(&mut self, weight: Weight, carried_ns: u64) {
        self.dispatch_weight = weight.get();
        self.carried_ns = carried_ns;
        self.dispatch_context = DispatchContext::empty();
    }

    pub(super) fn start_with_context(
        &mut self,
        weight: Weight,
        carried_ns: u64,
        context: DispatchContext,
    ) {
        let weight = Weight::checked(
            weight.get(),
            context.nice,
            context.pid,
            context.cpu,
            context.queue_depth,
            context.generation,
            "start",
        );
        self.start(weight, carried_ns);
        self.dispatch_context = context;
    }

    pub(super) fn charge(&mut self, service_ns: u64) {
        let context = self.dispatch_context;
        let weight = Weight::checked(
            self.dispatch_weight,
            context.nice,
            context.pid,
            context.cpu,
            context.queue_depth,
            context.generation,
            "charge",
        );
        self.vruntime = self
            .vruntime
            .saturating_add(scaled(service_ns.saturating_sub(self.carried_ns), weight));
    }
}

#[derive(Default)]
pub(super) struct Clock {
    weighted_runtime: u128,
    weight: u64,
}

impl Clock {
    pub(super) fn include(&mut self, vruntime: u64, weight: Weight) {
        self.weighted_runtime += u128::from(vruntime) * u128::from(weight.get());
        self.weight += weight.get();
    }

    pub(super) fn virtual_time(&self) -> Option<u64> {
        (self.weight != 0).then(|| (self.weighted_runtime / u128::from(self.weight)) as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_supported_nice_value_has_a_nonzero_weight() {
        for nice in -10..=10 {
            assert_ne!(weight(nice).get(), 0, "nice={nice}");
        }
    }

    #[test]
    #[should_panic(
        expected = "EEVDF invalid weight=0 nice=-3 pid=17 cpu=1 queue_depth=4 generation=9 call_path=charge"
    )]
    fn zero_weight_diagnostic_contains_dispatch_context() {
        let mut entity = Entity::new();
        entity.dispatch_weight = 0;
        entity.dispatch_context = DispatchContext::new(-3, 17, 1, 4, 9);
        entity.charge(1);
    }

    #[test]
    fn entity_lifecycle_preserves_nonzero_weight() {
        let mut entity = Entity::new();
        let weight = weight(-5);
        entity.place(0, &[100], 20, weight);
        entity.start(weight, 0);
        entity.charge(20_000_000);
        assert!(entity.vruntime > 100);
    }
}
