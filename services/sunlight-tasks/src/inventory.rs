use super::contains_ascii;
use sunlight_ipc::{
    demand, ipc_call_timeout, nameserver_lookup_timeout, service_lifecycle as lifecycle, IpcMsg,
};

#[derive(Clone, Copy, Default)]
pub struct Unit {
    pub name: [u8; 32],
    pub flags: u64,
    pub pid: u32,
    pub restarts: u32,
    pub generation: u64,
}

pub fn name(reply: &IpcMsg) -> [u8; 32] {
    let mut result = [0; 32];
    for (slot, word) in result.chunks_exact_mut(8).zip(reply.words) {
        slot.copy_from_slice(&word.to_le_bytes());
    }
    result
}

impl Unit {
    pub fn text(&self) -> &str {
        core::str::from_utf8(super::trim_zeros(&self.name)).unwrap_or("")
    }
    pub fn state(&self) -> &'static str {
        lifecycle::State::label(self.flags as u8)
    }
    pub fn startup(&self) -> &'static str {
        match (self.flags >> 24) as u8 {
            1 => "Resident",
            2 => "On demand",
            0 => "Manual / disabled",
            _ => "Unknown",
        }
    }
    pub fn readiness(&self) -> &'static str {
        lifecycle::Readiness::label((self.flags >> 8) as u8)
    }
    fn decode(name: [u8; 32], reply: IpcMsg) -> Self {
        Self {
            name,
            flags: reply.words[0],
            pid: reply.words[1] as u32,
            restarts: (reply.words[1] >> 32) as u32,
            generation: reply.words[2],
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Dependency {
    pub unit: Unit,
    pub flags: u64,
}

impl Dependency {
    pub fn kind(&self) -> &'static str {
        match self.flags & 255 {
            lifecycle::DEP_REQUIRES => "Requires",
            lifecycle::DEP_AFTER => "After",
            lifecycle::DEP_WANTS => "Wants",
            _ => "Unknown",
        }
    }
    pub fn state(&self) -> &'static str {
        if self.flags & lifecycle::DEP_SKIPPED != 0 {
            "Skipped"
        } else if self.flags & lifecycle::DEP_AVAILABLE != 0 {
            "Available"
        } else {
            "Unavailable"
        }
    }
}

const LIMIT: usize = 64;
pub struct Inventory {
    rows: [Unit; LIMIT],
    count: usize,
    pub visible: usize,
    order: [usize; LIMIT],
    pub selected: [u8; 32],
    pub offset: usize,
    pub sort: usize,
    pub descending: bool,
    pub filter: usize,
    pub stale: bool,
    pub dependencies: bool,
    pub collapsed: bool,
    pub edges: [Dependency; 32],
    pub edge_count: usize,
    pub edge_offset: usize,
    pub edge_error: bool,
}

impl Inventory {
    pub fn new() -> Self {
        Self {
            rows: [Unit::default(); LIMIT],
            count: 0,
            visible: 0,
            order: [0; LIMIT],
            selected: [0; 32],
            offset: 0,
            sort: 0,
            descending: false,
            filter: 0,
            stale: true,
            dependencies: false,
            collapsed: false,
            edges: [Dependency::default(); 32],
            edge_count: 0,
            edge_offset: 0,
            edge_error: false,
        }
    }
    pub fn row(&self, index: usize) -> Unit {
        self.rows[self.order[index]]
    }
    pub fn current(&self) -> Option<Unit> {
        (0..self.visible)
            .map(|index| self.row(index))
            .find(|row| row.name == self.selected)
    }
    pub fn select(&mut self, index: usize) {
        if index < self.visible && self.selected != self.row(index).name {
            self.selected = self.row(index).name;
            self.edge_count = 0;
            self.edge_offset = 0;
            self.edge_error = true;
        }
    }
    pub fn arrange(&mut self, query: &[u8]) {
        self.visible = 0;
        for (index, unit) in self.rows[..self.count].iter().enumerate() {
            if (self.filter == 0 || unit.flags as u8 as usize + 1 == self.filter)
                && contains_ascii(unit.text().as_bytes(), query)
            {
                self.order[self.visible] = index;
                self.visible += 1;
            }
        }
        let rows = &self.rows;
        self.order[..self.visible].sort_unstable_by(|left, right| {
            let first = rows[*left];
            let second = rows[*right];
            let order = match self.sort {
                1 => first.state().cmp(second.state()),
                2 => first.startup().cmp(second.startup()),
                3 => first.pid.cmp(&second.pid),
                4 => first.restarts.cmp(&second.restarts),
                _ => first.name.cmp(&second.name),
            };
            (if self.descending {
                order.reverse()
            } else {
                order
            })
            .then(first.name.cmp(&second.name))
        });
        if self.current().is_none() {
            self.select(0);
        }
        self.offset = self.offset.min(self.visible.saturating_sub(1));
    }
    pub fn refresh(&mut self, query: &[u8]) {
        self.stale = true;
        let Some(cap) = nameserver_lookup_timeout("sunlightd", 35) else {
            return;
        };
        let start = sunlight_ipc::monotonic_millis();
        let call = |request| {
            let remaining =
                80u64.checked_sub(sunlight_ipc::monotonic_millis().saturating_sub(start))?;
            if remaining == 0 {
                return None;
            }
            ipc_call_timeout(cap, request, remaining.min(25)).ok()
        };
        let mut rows = [Unit::default(); LIMIT];
        let mut count = 0;
        for index in 0..LIMIT {
            let Some(reply) = call(IpcMsg::with_label(lifecycle::LIST).word(0, index as u64))
            else {
                return;
            };
            if reply.label == 0 {
                break;
            }
            if reply.label != 1 {
                return;
            }
            let unit = Unit {
                name: name(&reply),
                ..Unit::default()
            };
            let Some(status) = demand::request(lifecycle::STATUS, unit.text())
                .and_then(call)
                .filter(|reply| reply.label == 1)
            else {
                return;
            };
            rows[index] = Unit::decode(unit.name, status);
            count += 1;
        }
        self.rows = rows;
        self.count = count;
        self.arrange(query);
        self.stale = false;
        if self.dependencies && !self.collapsed {
            self.load_dependencies();
        }
    }
    pub fn load_dependencies(&mut self) {
        self.edge_error = true;
        self.edge_count = 0;
        let Some(unit) = self.current() else { return };
        let Some(cap) = nameserver_lookup_timeout("sunlightd", 25) else {
            return;
        };
        let Some(base) = demand::request(lifecycle::DEPENDENCIES, unit.text()) else {
            return;
        };
        let start = sunlight_ipc::monotonic_millis();
        for (index, edge) in self.edges.iter_mut().enumerate() {
            if sunlight_ipc::monotonic_millis().saturating_sub(start) >= 50 {
                return;
            }
            let mut request = base;
            request.words[3] |= (index as u64) << 56;
            let Ok(reply) = ipc_call_timeout(cap, request, 25) else {
                return;
            };
            match reply.label & 255 {
                lifecycle::DEP_END => {
                    self.edge_error = false;
                    break;
                }
                lifecycle::DEP_AFTER | lifecycle::DEP_WANTS | lifecycle::DEP_REQUIRES => {
                    edge.unit.name = name(&reply);
                    edge.flags = reply.label;
                    self.edge_count += 1;
                }
                _ => return,
            }
        }
        self.edge_offset = self.edge_offset.min(self.edge_count.saturating_sub(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifecycle_fields_sort_filter_and_identity() {
        let mut inventory = Inventory::new();
        let reply = IpcMsg::with_label(1)
            .word(0, 3 | (2 << 24))
            .word(1, 42 | (7 << 32))
            .word(2, 9);
        let unit = Unit::decode(sunlight_ipc::telemetry::executable_name(b"server"), reply);
        assert_eq!(
            (
                unit.pid,
                unit.restarts,
                unit.generation,
                unit.state(),
                unit.startup()
            ),
            (42, 7, 9, "ready", "On demand")
        );
        inventory.rows[0] = unit;
        inventory.rows[1] = Unit {
            name: sunlight_ipc::telemetry::executable_name(b"other"),
            flags: 6,
            ..unit
        };
        inventory.count = 2;
        inventory.arrange(b"SER");
        assert_eq!(inventory.visible, 1);
        inventory.sort = 1;
        inventory.arrange(b"");
        assert_eq!(inventory.current().unwrap().name, unit.name);
        inventory.filter = 7;
        inventory.arrange(b"");
        assert_eq!(inventory.current().unwrap().state(), "failed");
        inventory.arrange(b"nothing");
        assert!(inventory.current().is_none());
    }
}
