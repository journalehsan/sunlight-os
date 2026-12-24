use super::*;
use sunlight_ipc::{IfaceSummary, InterfaceKind, IpcMsg, LinkState, NetworkdMsg};
use sunlight_telemetry::MemoryView;
use sunlight_ui::graph::History;

pub const MISSING: u16 = u16::MAX;
pub const WINDOW: u64 = 60_000_000_000;

#[derive(Clone, Copy)]
pub struct PointSample {
    pub cpu: u16,
    pub memory: u16,
    pub cores: [u16; MAX_CORES],
    pub rates: Option<[u64; 2]>,
}

impl PointSample {
    const EMPTY: Self = Self {
        cpu: MISSING,
        memory: MISSING,
        cores: [MISSING; MAX_CORES],
        rates: None,
    };
    pub fn value(&self, metric: usize) -> Option<u64> {
        let value = match metric {
            0 => self.cpu,
            1 => self.memory,
            2 | 3 => return self.rates.map(|rates| rates[metric - 2]),
            _ => *self.cores.get(metric - 4)?,
        };
        (value != MISSING).then_some(u64::from(value))
    }
}

pub struct Samples {
    pub history: History<PointSample, 128>,
    pub latest: PointSample,
    pub stale: bool,
    pub interface: Option<IfaceSummary>,
    previous: Option<(u64, [u64; 2])>,
    last: u64,
}

fn rates(previous: Option<(u64, [u64; 2])>, time: u64, bytes: [u64; 2]) -> Option<[u64; 2]> {
    let (stamp, base) = previous?;
    let elapsed = time.checked_sub(stamp)?;
    let rate = |index: usize| {
        u64::try_from(
            (u128::from(bytes[index].checked_sub(base[index])?) * 1_000_000_000)
                .checked_div(u128::from(elapsed))?,
        )
        .ok()
    };
    Some([rate(0)?, rate(1)?])
}

fn interface() -> Option<IfaceSummary> {
    let cap = sunlight_ipc::nameserver_lookup_timeout("networkd", 20)?;
    for index in 0..4 {
        let request = IpcMsg::with_label(NetworkdMsg::LIST_INTERFACES).word(0, index);
        let reply = sunlight_ipc::ipc_call_timeout(cap, request, 20).ok()?;
        let entry = sunlight_ipc::unpack_iface_summary(&reply)?;
        if entry.kind != InterfaceKind::Loopback {
            return Some(entry);
        }
        if index + 1 >= u64::from(entry.total) {
            break;
        }
    }
    None
}

impl Samples {
    pub fn new() -> Self {
        Self {
            history: History::new(PointSample::EMPTY),
            latest: PointSample::EMPTY,
            stale: true,
            interface: None,
            previous: None,
            last: 0,
        }
    }
    pub fn gap(&mut self) {
        if self.last != 0 {
            self.history.push(self.last + 1, PointSample::EMPTY);
        }
        self.previous = None;
    }
    pub fn record(&mut self, reader: &Monitor, interval_ms: u64) {
        let snapshot = reader.snapshot();
        let stamp = snapshot.sample_time_ns;
        if stamp.saturating_sub(self.last) > (interval_ms.max(1000) + 750) * 1_000_000 {
            self.gap();
        }
        self.stale = false;
        self.last = stamp;
        let memory = MemoryView::from_snapshot(snapshot);
        let mut point = PointSample::EMPTY;
        point.cpu = reader.total_cpu().unwrap_or(MISSING);
        if let (Some(used), Some(total)) = (memory.resident, memory.tracked) {
            if total > 0 && used <= total {
                point.memory = ram_usage_bp(used, total);
            }
        }
        for index in 0..snapshot.cpu_telemetry.count.min(MAX_CORES) {
            point.cores[index] = reader.core_cpu(index).unwrap_or(MISSING);
        }
        let next = interface();
        let key = |entry: IfaceSummary| {
            (
                entry.id,
                entry.kind,
                entry.name,
                entry.link,
                entry.addr,
                entry.admin,
            )
        };
        if next.map(key) != self.interface.map(key) {
            self.previous = None;
        }
        self.interface = next;
        if next.is_some_and(|entry| {
            matches!(entry.link, LinkState::Up | LinkState::Carrier)
                && entry.admin == sunlight_ipc::AdminState::Enabled
        }) {
            let bytes = [snapshot.net_rx_bytes, snapshot.net_tx_bytes];
            point.rates = rates(self.previous, stamp, bytes);
            self.previous = Some((stamp, bytes));
        } else {
            self.previous = None;
        }
        self.latest = point;
        self.history.push(stamp, point);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_rates_reject_resets_and_zero_time() {
        let base = Some((10, [10, 20]));
        assert_eq!(rates(None, 20, [12, 24]), None);
        assert_eq!(rates(base, 10, [12, 24]), None);
        assert_eq!(rates(base, 20, [9, 25]), None);
        assert_eq!(rates(base, 500_000_010, [12, 24]), Some([4, 8]));
        assert_eq!(rates(Some((0, [u64::MAX, 0])), 10, [0, 1]), None);
    }
}
