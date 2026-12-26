use super::{profile, BenchApp, Stage, DEFAULT_RUNS};
use sunlight_ipc::{
    ipc_call_timeout, monotonic_now_ns, nameserver_lookup_timeout, sgp::SgpMsg, IpcMsg,
};

pub const STAGES: [usize; 5] = [0, 1, 2, 3, 5];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    Unknown,
    Rr,
    Eevdf,
}

impl Policy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rr => "RR",
            Self::Eevdf => "EEVDF",
            Self::Unknown => "Unavailable",
        }
    }
}

pub fn display_round_trip() -> Option<(u64, u64)> {
    let display = nameserver_lookup_timeout("display_server", 100)?;
    let resolution = sunlight_ipc::monotonic_resolution_ns().ok()? as u64;
    let before = monotonic_now_ns().ok()?;
    let result =
        ipc_call_timeout(display, IpcMsg::with_label(SgpMsg::GET_SCREEN_INFO), 100).ok()?;
    let elapsed = monotonic_now_ns().ok()?.checked_sub(before)?;
    (result.label == SgpMsg::REPLY && result.words[0] > 0 && resolution > 0)
        .then_some((elapsed, resolution))
}

fn delta(cycles: u64, baseline: u64) -> Option<i128> {
    if cycles == 0 || baseline == 0 {
        return None;
    }
    let difference = i128::from(cycles) - i128::from(baseline);
    let reference = i128::from(baseline);
    Some(difference.signum() * ((difference.abs() * 1000 + reference / 2) / reference))
}

impl BenchApp {
    pub fn policy(&self) -> Policy {
        if self.telemetry_ptr.is_null() {
            return Policy::Unknown;
        }
        let code =
            unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*self.telemetry_ptr)._pad[0])) };
        match code {
            1 => Policy::Rr,
            2 => Policy::Eevdf,
            _ => Policy::Unknown,
        }
    }

    fn rr_key(&self) -> alloc::string::String {
        alloc::format!(
            "account:{}:sunbench:rr:v1:{}:{}:{}",
            sunlight_ipc::getuid(),
            env!("CARGO_PKG_VERSION"),
            profile::detect_profile(),
            self.ncores
        )
    }

    pub fn load_reference(&mut self) {
        if !self.gui || self.policy() != Policy::Eevdf {
            return;
        }
        let mut bytes = [0u8; STAGES.len() * 8 + 1];
        if sunlight_ipc::notification_kv_get_into(&self.rr_key(), &mut bytes)
            == Some(STAGES.len() * 8)
        {
            for (index, chunk) in STAGES.into_iter().zip(bytes.chunks_exact(8)) {
                self.rr_cycles[index] = u64::from_le_bytes(chunk.try_into().unwrap());
            }
        }
    }

    pub fn save_reference(&self) {
        if !self.gui || self.policy() != Policy::Rr || self.completed_runs != DEFAULT_RUNS {
            return;
        }
        let mut bytes = [0u8; STAGES.len() * 8];
        for (index, chunk) in STAGES.into_iter().zip(bytes.chunks_exact_mut(8)) {
            let mut cycles = self
                .run_summaries
                .map(|run| run.entries[index].map_or(0, |entry| entry.cycles));
            if cycles.contains(&0) {
                return;
            }
            cycles.sort_unstable();
            chunk.copy_from_slice(&cycles[DEFAULT_RUNS / 2].to_le_bytes());
        }
        if sunlight_ipc::notification_kv_put(&self.rr_key(), &bytes) {
            sunlight_ipc::debug_log("[BENCH] RR reference saved");
        } else {
            sunlight_ipc::debug_log("[BENCH] RR reference unavailable");
        }
    }

    pub fn delta_tenths(&self, index: usize, cycles: u64) -> Option<i128> {
        if self.warming_up || self.policy() != Policy::Eevdf || self.stage == Stage::Ready {
            return None;
        }
        delta(cycles, self.rr_cycles[index])
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn cycle_change_is_signed_and_needs_a_reference() {
        assert_eq!(super::delta(876, 1000), Some(-124));
        assert_eq!(super::delta(11, 9), Some(222));
        assert_eq!(super::delta(99, 0), None);
        assert_eq!(super::delta(u64::MAX, u64::MAX), Some(0));
    }
}
