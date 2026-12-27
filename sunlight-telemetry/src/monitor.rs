use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PollStatus {
    Fresh,
    Unchanged,
    Busy,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ProcessIdentity {
    pub pid: u32,
    pub generation: u32,
}

#[derive(Clone, Copy, Default)]
struct Group {
    tgid: u32,
    leader: Option<ProcessIdentity>,
    parent: u32,
    cpu: bool,
}

pub(super) struct Validity {
    cores: [bool; MAX_CORES],
    total: bool,
    groups: [Group; MAX_PROCESSES],
    count: usize,
}

impl Validity {
    fn new() -> Self {
        Self {
            cores: [false; MAX_CORES],
            total: false,
            groups: [Group::default(); MAX_PROCESSES],
            count: 0,
        }
    }

    pub(super) fn observe(&mut self, reader: &Telemetry, next: &SystemSnapshot) {
        let prev = &reader.last_snapshot;
        let interval = reader.last_sample_time_ns != 0
            && next.sample_time_ns > reader.last_sample_time_ns
            && next.cpu_count != 0
            && next.cpu_count == prev.cpu_count
            && next.cpu_telemetry.count == prev.cpu_telemetry.count;
        self.cores.fill(false);
        for (index, measured) in self.cores[..next.cpu_telemetry.count]
            .iter_mut()
            .enumerate()
        {
            let prior = prev.cpu_counters[index];
            let current = next.cpu_counters[index];
            *measured = interval
                && next.accounting_version >= 4
                && current.elapsed_ns > prior.elapsed_ns
                && current.busy_ns >= prior.busy_ns
                && current.busy_ns - prior.busy_ns <= current.elapsed_ns - prior.elapsed_ns;
        }
        self.total = next.cpu_telemetry.count != 0
            && next.cpu_telemetry.count == usize::from(next.cpu_count)
            && self.cores[..next.cpu_telemetry.count]
                .iter()
                .all(|valid| *valid);

        self.count = 0;
        for process in &next.procs[..next.proc_count] {
            let tgid = if process.tgid == 0 {
                process.pid
            } else {
                process.tgid
            };
            let cpu = interval
                && (0..MAX_PROCESSES).any(|index| {
                    reader.last_pids[index] == process.pid
                        && reader.last_generations[index] == process.generation
                        && reader.last_runtime_by_pid[index] <= process.cpu_ticks
                });
            let index = self.groups[..self.count]
                .iter()
                .position(|group| group.tgid == tgid)
                .unwrap_or_else(|| {
                    let index = self.count;
                    self.count += 1;
                    self.groups[index] = Group {
                        tgid,
                        cpu: true,
                        ..Group::default()
                    };
                    index
                });
            let group = &mut self.groups[index];
            group.cpu &= cpu;
            if process.pid == tgid && process.generation != 0 {
                group.leader = Some(ProcessIdentity {
                    pid: tgid,
                    generation: process.generation,
                });
                group.parent = process.ppid;
            }
        }
    }
}

/// Caller-owned monitor reader. CPU validity and group identity accompany the
/// same stable publication as the legacy Tasks Monitor values.
pub struct Monitor {
    reader: Telemetry,
    validity: Validity,
}

impl Monitor {
    pub fn from_reader(mut reader: Telemetry) -> Self {
        reader.interval_ns = 0;
        Self {
            reader,
            validity: Validity::new(),
        }
    }

    pub fn unavailable() -> Self {
        Self {
            reader: Telemetry::unavailable(),
            validity: Validity::new(),
        }
    }

    pub fn init() -> Result<Self, &'static str> {
        Ok(Self {
            reader: Telemetry::init()?,
            validity: Validity::new(),
        })
    }

    pub fn poll(&mut self) -> PollStatus {
        self.reader.poll_inner(Some(&mut self.validity))
    }

    pub fn rebase_cpu(&mut self) {
        self.reader.last_sample_time_ns = 0;
        self.validity.total = false;
        self.validity.cores.fill(false);
        for group in &mut self.validity.groups[..self.validity.count] {
            group.cpu = false;
        }
    }

    pub fn snapshot(&self) -> &SystemSnapshot {
        self.reader.snapshot()
    }

    pub fn total_cpu(&self) -> Option<u16> {
        self.validity.total.then_some(self.snapshot().cpu_used_bp)
    }

    pub fn core_cpu(&self, index: usize) -> Option<u16> {
        self.validity
            .cores
            .get(index)
            .copied()
            .filter(|valid| *valid)
            .map(|_| self.snapshot().cpu_telemetry.cores[index].load_bp)
    }

    pub fn process_cpu(&self, index: usize) -> Option<u16> {
        let group = self
            .validity
            .groups
            .get(index)
            .filter(|_| index < self.validity.count)?;
        group.cpu.then_some(self.snapshot().procs[index].cpu_bp)
    }

    pub fn identity(&self, index: usize) -> Option<ProcessIdentity> {
        self.validity
            .groups
            .get(index)
            .filter(|_| index < self.validity.count)?
            .leader
    }

    pub fn parent_pid(&self, index: usize) -> Option<u32> {
        self.identity(index)?;
        (self.snapshot().accounting_version >= 6).then_some(self.validity.groups[index].parent)
    }

    pub fn process_memory(&self, index: usize) -> ProcessMemory {
        let snapshot = self.snapshot();
        let Some(process) = snapshot.procs[..snapshot.proc_count].get(index) else {
            return ProcessMemory::default();
        };
        if snapshot.accounting_version < 5 {
            return ProcessMemory {
                mapped: (process.mem_kb != 0).then_some(u64::from(process.mem_kb) * 1024),
                ..ProcessMemory::default()
            };
        }
        // ABI 5/6 leave all three quantities zero when the producer could
        // not measure the row. A live address space with no present user
        // pages is indistinguishable from that case.
        if process.metrics.mapped_bytes == 0 {
            return ProcessMemory::default();
        }
        ProcessMemory {
            private: Some(process.metrics.private_bytes),
            shared: Some(process.metrics.shared_bytes),
            mapped: Some(process.metrics.mapped_bytes),
        }
    }

    /// The ABI only has a numeric PPID. Show links between observed leaders
    /// when the parent predates the child; unresolved links stay at the root.
    pub fn parent(&self, index: usize) -> Option<usize> {
        self.identity(index)?;
        let snapshot = self.snapshot();
        if snapshot.accounting_version < 6 {
            return None;
        }
        let pid = self.validity.groups[index].parent;
        let child = snapshot.procs[index].uptime_secs;
        (0..self.validity.count).find(|&parent| {
            parent != index
                && self
                    .identity(parent)
                    .is_some_and(|identity| identity.pid == pid)
                && snapshot.procs[parent].uptime_secs > child
                && self.validity.groups[parent].parent != snapshot.procs[index].pid
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ProcessMemory {
    pub private: Option<u64>,
    pub shared: Option<u64>,
    pub mapped: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MemoryView {
    pub tracked: Option<u64>,
    pub resident: Option<u64>,
    pub free: Option<u64>,
    pub private: Option<u64>,
    pub shared: Option<u64>,
    pub kernel: Option<u64>,
    pub page_tables: Option<u64>,
    pub ramfs_data: Option<u64>,
    pub ramfs_metadata: Option<u64>,
    pub pinned_boot: Option<u64>,
    pub cache: Option<u64>,
    pub swap_logical: Option<u64>,
    pub swap_physical: Option<u64>,
}

impl MemoryView {
    pub fn breakdown(&self, ledger: &MemoryAccountingSnapshot) -> Option<[u64; 6]> {
        let private = self.private?;
        let shared = self.shared?;
        let kernel = self.kernel?;
        let ramfs = self
            .ramfs_data?
            .checked_add(self.ramfs_metadata.unwrap_or(0))?;
        let remaining = [
            self.page_tables?,
            self.cache?,
            ledger.graphics_buffer_bytes,
            ledger.device_dma_bytes,
            self.swap_physical?,
            ledger.other_accounted_bytes,
            ledger.unclassified_bytes,
            self.pinned_boot.unwrap_or(0),
        ]
        .into_iter()
        .try_fold(0u64, u64::checked_add)?;
        let parts = [private, shared, kernel, ramfs, remaining, self.free?];
        let sum = parts.into_iter().try_fold(0u64, u64::checked_add)?;
        (ledger.conservation_ok()
            && ledger.flags & MemoryAccountingSnapshot::FLAG_SNAPSHOT_CONSISTENT != 0
            && ledger.conservation_delta_bytes == 0
            && sum == self.tracked?
            && self.free? <= ledger.managed_bytes
            && self.resident?.checked_add(self.free?)? == sum)
            .then_some(parts)
    }

    pub fn from_snapshot(snapshot: &SystemSnapshot) -> Self {
        let ledger = &snapshot.mem_acct;
        if ledger.managed_bytes == 0 {
            return Self::default();
        }
        Self {
            tracked: Some(ledger.tracked_capacity_bytes()),
            resident: Some(ledger.tracked_resident_bytes()),
            free: Some(ledger.free_bytes),
            private: Some(ledger.task_private_unique_bytes),
            shared: Some(ledger.shared_memory_unique_bytes),
            kernel: Some(ledger.kernel_total_bytes()),
            page_tables: Some(ledger.page_table_bytes),
            ramfs_data: Some(ledger.ramfs_file_data_bytes),
            ramfs_metadata: (ledger.ramfs_metadata_available()
                && ledger.flags & MemoryAccountingSnapshot::FLAG_RAMFS_METADATA_UNAVAILABLE == 0)
                .then_some(ledger.ramfs_metadata_bytes),
            pinned_boot: ledger.pinned_boot_bytes(),
            cache: (ledger.flags & MemoryAccountingSnapshot::FLAG_CACHE_IS_REAL_OWNERSHIP != 0)
                .then(|| ledger.cache_total_bytes()),
            swap_logical: Some(ledger.zram_logical_bytes),
            swap_physical: Some(ledger.zram_physical_bytes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_require_conservation_and_exclude_reserved_and_logical_swap() {
        let mut snapshot = SystemSnapshot::default();
        let ledger = &mut snapshot.mem_acct;
        ledger.managed_bytes = 100;
        ledger.free_bytes = 25;
        ledger.task_private_unique_bytes = 40;
        ledger.shared_memory_unique_bytes = 10;
        ledger.kernel_heap_bytes = 15;
        ledger.ramfs_file_data_bytes = 5;
        ledger.zram_physical_bytes = 5;
        ledger.zram_logical_bytes = 50;
        ledger.reserved_bytes = 90;
        ledger.retained_boot_image_bytes = 20;
        ledger.flags = MemoryAccountingSnapshot::FLAG_RETAINED_BOOT_IMAGE_MEASURED
            | MemoryAccountingSnapshot::FLAG_CACHE_IS_REAL_OWNERSHIP
            | MemoryAccountingSnapshot::FLAG_SNAPSHOT_CONSISTENT
            | MemoryAccountingSnapshot::FLAG_CONSERVATION_OK;
        let segments = |snapshot: &SystemSnapshot| {
            MemoryView::from_snapshot(snapshot).breakdown(&snapshot.mem_acct)
        };
        assert_eq!(segments(&snapshot), Some([40, 10, 15, 5, 25, 25]));
        snapshot.mem_acct.unclassified_bytes = 1;
        assert_eq!(segments(&snapshot), None);
        snapshot.mem_acct.unclassified_bytes = 0;
        snapshot.mem_acct.flags &= !MemoryAccountingSnapshot::FLAG_CONSERVATION_OK;
        assert_eq!(segments(&snapshot), None);
    }

    #[test]
    fn physical_view_keeps_pinned_and_shared_out_of_managed_free() {
        let mut snapshot = SystemSnapshot::default();
        assert_eq!(MemoryView::from_snapshot(&snapshot), MemoryView::default());
        snapshot.mem_acct.managed_bytes = 120;
        snapshot.mem_acct.free_bytes = 20;
        snapshot.mem_acct.shared_memory_unique_bytes = 10;
        snapshot.mem_acct.retained_boot_image_bytes = 40;
        snapshot.mem_acct.flags = MemoryAccountingSnapshot::FLAG_RETAINED_BOOT_IMAGE_MEASURED;
        let view = MemoryView::from_snapshot(&snapshot);
        assert_eq!(
            (view.tracked, view.resident, view.free),
            (Some(160), Some(140), Some(20))
        );
        assert_eq!(
            (view.shared, view.ramfs_metadata, view.cache),
            (Some(10), None, None)
        );
    }

    #[test]
    fn monitor_matches_legacy_rates_and_rejects_recycled_or_regressed_inputs() {
        let mut monitor = Monitor::unavailable();
        let mut page = SystemSnapshot::default();
        let mut legacy = Telemetry::unavailable();
        page.accounting_version = 6;
        page.cpu_count = 1;
        page.cpu_telemetry.count = 1;
        page.proc_count = 2;
        page.procs[0].pid = 11;
        page.procs[0].tgid = 10;
        page.procs[0].generation = 21;
        page.procs[1].pid = 10;
        page.procs[1].tgid = 10;
        page.procs[1].generation = 20;
        let observe = |monitor: &mut Monitor, legacy: &mut Telemetry, raw: SystemSnapshot| {
            let mut candidate = raw;
            monitor.validity.observe(&monitor.reader, &candidate);
            monitor.reader.compute_cpu_usage(&mut candidate);
            aggregate_thread_groups(&mut candidate);
            monitor.reader.last_snapshot = candidate;
            let mut original = raw;
            legacy.compute_cpu_usage(&mut original);
            aggregate_thread_groups(&mut original);
            legacy.last_snapshot = original;
        };
        const SECOND: u64 = 1_000_000_000;
        page.sample_time_ns = SECOND;
        page.cpu_counters[0].elapsed_ns = SECOND;
        observe(&mut monitor, &mut legacy, page);
        assert_eq!(monitor.total_cpu(), None);
        assert_eq!(monitor.process_cpu(0), None);
        assert_eq!(
            monitor.identity(0),
            Some(ProcessIdentity {
                pid: 10,
                generation: 20
            })
        );
        page.sample_time_ns = 2 * SECOND;
        page.cpu_counters[0].elapsed_ns = 2 * SECOND;
        page.cpu_counters[0].busy_ns = SECOND / 2;
        page.procs[0].cpu_ticks = SECOND / 10;
        page.procs[1].cpu_ticks = SECOND / 5;
        observe(&mut monitor, &mut legacy, page);
        assert_eq!(monitor.total_cpu(), Some(legacy.snapshot().cpu_used_bp));
        assert_eq!(monitor.total_cpu(), Some(5000));
        assert_eq!(monitor.core_cpu(0), Some(5000));
        assert_eq!(
            monitor.process_cpu(0),
            Some(legacy.snapshot().procs[0].cpu_bp)
        );
        assert_eq!(monitor.process_cpu(0), Some(3000));
        page.sample_time_ns = 3 * SECOND;
        page.cpu_counters[0].elapsed_ns = 3 * SECOND;
        page.cpu_counters[0].busy_ns = 5;
        page.procs[1].generation += 10;
        observe(&mut monitor, &mut legacy, page);
        assert_eq!(monitor.total_cpu(), None);
        assert_eq!(monitor.core_cpu(0), None);
        assert_eq!(monitor.process_cpu(0), None);
        assert_eq!(
            monitor.identity(0),
            Some(ProcessIdentity {
                pid: 10,
                generation: 30
            })
        );
    }
}
