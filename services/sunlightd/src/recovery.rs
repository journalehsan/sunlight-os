use sunlight_ipc::service_lifecycle::RecoveryReason;

const MAX_ATTEMPTS: u64 = 16;

#[derive(Clone, Copy, Debug)]
pub struct RecoveryPolicy {
    pub initial_ms: u64,
    pub max_ms: u64,
    pub attempts: u64,
    pub window_ms: u64,
    pub stable_ms: u64,
}

impl RecoveryPolicy {
    pub fn valid(self) -> bool {
        (1..=MAX_ATTEMPTS).contains(&self.attempts)
            && (1..=self.max_ms).contains(&self.initial_ms)
            && self.max_ms <= self.window_ms
            && self.window_ms <= 3_600_000
            && (self.window_ms..=3_600_000).contains(&self.stable_ms)
    }
}

#[derive(Default, Debug)]
pub struct Recovery {
    attempts: heapless::Deque<u64, { MAX_ATTEMPTS as usize }>,
    failures: heapless::Deque<u64, { MAX_ATTEMPTS as usize + 1 }>,
    streak: u32,
    pub ready_since: Option<u64>,
    pub last_exit: RecoveryReason,
    pub stop_reason: RecoveryReason,
    pub blocked: RecoveryReason,
}

impl Recovery {
    pub fn reset(&mut self) {
        self.attempts.clear();
        self.failures.clear();
        self.streak = 0;
        self.ready_since = None;
        self.stop_reason = RecoveryReason::None;
        self.blocked = RecoveryReason::None;
    }

    pub fn settle_stable(&mut self, policy: RecoveryPolicy, now: u64) {
        if self
            .ready_since
            .is_some_and(|since| now.saturating_sub(since) >= policy.stable_ms)
        {
            self.reset();
        }
    }

    pub fn remaining(&self, policy: RecoveryPolicy, now: u64) -> u64 {
        policy.attempts.saturating_sub(
            self.attempts
                .iter()
                .filter(|&&at| now.saturating_sub(at) < policy.window_ms)
                .count() as u64,
        )
    }

    pub fn recent_failures(&self, policy: RecoveryPolicy, now: u64) -> u64 {
        self.failures
            .iter()
            .filter(|&&at| now.saturating_sub(at) < policy.window_ms)
            .count() as u64
    }

    pub fn record_attempt(&mut self, policy: RecoveryPolicy, now: u64) -> bool {
        while self
            .attempts
            .front()
            .is_some_and(|&at| now.saturating_sub(at) >= policy.window_ms)
        {
            self.attempts.pop_front();
        }
        self.remaining(policy, now) != 0 && self.attempts.push_back(now).is_ok()
    }

    pub fn retry_at(&mut self, policy: RecoveryPolicy, now: u64) -> Option<u64> {
        if self.remaining(policy, now) == 0 {
            self.blocked = RecoveryReason::BudgetExhausted;
            return None;
        }
        let delay = policy
            .initial_ms
            .saturating_mul(1 << self.streak.min(31))
            .min(policy.max_ms);
        self.streak = self.streak.saturating_add(1);
        Some(now.saturating_add(delay))
    }

    pub fn record_exit(&mut self, policy: RecoveryPolicy, reason: RecoveryReason, now: u64) {
        self.ready_since = None;
        self.last_exit = reason;
        self.stop_reason = RecoveryReason::None;
        if matches!(
            reason,
            RecoveryReason::UnexpectedExit
                | RecoveryReason::StartupFailed
                | RecoveryReason::ReadinessTimeout
        ) {
            if self.failures.is_full() {
                self.failures.pop_front();
            }
            let _ = self.failures.push_back(now);
        }
        while self
            .failures
            .front()
            .is_some_and(|&at| now.saturating_sub(at) >= policy.window_ms)
        {
            self.failures.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLICY: RecoveryPolicy = RecoveryPolicy {
        initial_ms: 250,
        max_ms: 8000,
        attempts: 5,
        window_ms: 60_000,
        stable_ms: 60_000,
    };

    #[test]
    fn consumes_launches_and_latches_after_fifth_retry() {
        let mut recovery = Recovery::default();
        let mut now = 0;
        for delay in [250, 500, 1000, 2000, 4000] {
            recovery.record_exit(POLICY, RecoveryReason::UnexpectedExit, now);
            assert_eq!(recovery.retry_at(POLICY, now), Some(now + delay));
            now += delay;
            assert!(recovery.record_attempt(POLICY, now));
        }
        recovery.record_exit(POLICY, RecoveryReason::StartupFailed, now);
        assert_eq!(recovery.recent_failures(POLICY, now), 6);
        assert_eq!(recovery.retry_at(POLICY, now), None);
        assert_eq!(recovery.remaining(POLICY, now + 60_000), 5);
        assert_eq!(recovery.blocked, RecoveryReason::BudgetExhausted);
        recovery.reset();
        assert!(recovery.retry_at(POLICY, now).is_some());
    }

    #[test]
    fn stable_ready_run_resets_streak_but_preserves_last_exit() {
        let mut recovery = Recovery::default();
        recovery.record_exit(POLICY, RecoveryReason::UnexpectedExit, 100);
        assert_eq!(recovery.retry_at(POLICY, 100), Some(350));
        assert!(recovery.record_attempt(POLICY, 350));
        recovery.ready_since = Some(500);
        recovery.settle_stable(POLICY, 60_499);
        assert_eq!(recovery.remaining(POLICY, 60_349), 4);
        recovery.settle_stable(POLICY, 60_500);
        assert_eq!(recovery.last_exit, RecoveryReason::UnexpectedExit);
        assert_eq!(recovery.retry_at(POLICY, 60_500), Some(60_750));
    }
}
