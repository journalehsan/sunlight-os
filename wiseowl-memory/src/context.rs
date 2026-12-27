//! Bounded, goal-aware context policy for the existing Wise Owl memory service.

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

pub const CONTEXT_PROTOCOL_VERSION: u16 = 1;
pub const CONTEXT_METADATA_BYTES: u64 = 96;
pub const MAX_CONTEXT_DEPENDENCIES: usize = 8;
pub const MAX_CONTEXT_PINS_PER_ITEM: usize = 8;
pub const MAX_CACHE_KEY_BYTES: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum ContextCategory {
    Goal = 1,
    Constraint = 2,
    Premise = 3,
    Intermediate = 4,
    Entity = 5,
    EvidenceReference = 6,
    RecentReference = 7,
    ProcedureReference = 8,
    CachedClaim = 9,
    RuntimeConfiguration = 10,
    MidTermReference = 11,
    LongTermReference = 12,
    VerificationState = 13,
    PendingOperation = 14,
}

impl ContextCategory {
    pub const fn is_working(self) -> bool {
        matches!(
            self,
            Self::Goal
                | Self::Constraint
                | Self::Premise
                | Self::Intermediate
                | Self::Entity
                | Self::EvidenceReference
                | Self::VerificationState
                | Self::PendingOperation
        )
    }

    pub const fn is_hot(self) -> bool {
        !self.is_working()
    }

    pub const fn is_recent(self) -> bool {
        matches!(self, Self::RecentReference)
    }

    pub const fn is_cache(self) -> bool {
        matches!(
            self,
            Self::ProcedureReference
                | Self::CachedClaim
                | Self::RuntimeConfiguration
                | Self::RecentReference
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum ContextTrust {
    UserProvided = 1,
    Verified = 2,
    Derived = 3,
    Temporary = 4,
    Inferred = 5,
    Cached = 6,
    Authoritative = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum ContextSensitivity {
    Public = 1,
    Session = 2,
    UserPrivate = 3,
    Secret = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, serde::Deserialize))]
pub struct ContextScope {
    pub request_id: Option<u64>,
    pub conversation_id: Option<u64>,
    pub session_id: Option<u64>,
    pub user_id: Option<u64>,
    pub owner_id: u64,
    pub shared: bool,
}

impl ContextScope {
    pub const fn request(request_id: u64, owner_id: u64) -> Self {
        Self {
            request_id: Some(request_id),
            conversation_id: None,
            session_id: None,
            user_id: None,
            owner_id,
            shared: false,
        }
    }

    pub const fn session(session_id: u64, user_id: u64, owner_id: u64) -> Self {
        Self {
            request_id: None,
            conversation_id: None,
            session_id: Some(session_id),
            user_id: Some(user_id),
            owner_id,
            shared: false,
        }
    }

    pub const fn conversation(
        conversation_id: u64,
        session_id: u64,
        user_id: u64,
        owner_id: u64,
    ) -> Self {
        Self {
            request_id: None,
            conversation_id: Some(conversation_id),
            session_id: Some(session_id),
            user_id: Some(user_id),
            owner_id,
            shared: false,
        }
    }

    pub const fn shared(owner_id: u64) -> Self {
        Self {
            request_id: None,
            conversation_id: None,
            session_id: None,
            user_id: None,
            owner_id,
            shared: true,
        }
    }

    fn visible_to(self, requester: Self, sensitivity: ContextSensitivity) -> bool {
        if matches!(sensitivity, ContextSensitivity::Secret) && self.owner_id != requester.owner_id
        {
            return false;
        }
        if self.shared && matches!(sensitivity, ContextSensitivity::Public) {
            return true;
        }
        if self.owner_id != requester.owner_id {
            return false;
        }
        if self.request_id.is_some() {
            return self.request_id == requester.request_id;
        }
        if self.conversation_id.is_some() {
            return self.conversation_id == requester.conversation_id;
        }
        if self.session_id.is_some() {
            return self.session_id == requester.session_id;
        }
        if self.user_id.is_some() {
            return self.user_id == requester.user_id;
        }
        self.shared && !matches!(sensitivity, ContextSensitivity::Secret)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "host", derive(serde::Serialize, serde::Deserialize))]
pub struct ContextItemId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, serde::Deserialize))]
pub struct ContextItem {
    pub id: ContextItemId,
    pub category: ContextCategory,
    pub scope: ContextScope,
    pub source_id: u64,
    pub source_revision: u64,
    pub created_at_ns: u64,
    pub last_access_ns: u64,
    pub expires_at_ns: Option<u64>,
    pub relevance: u16,
    pub trust: ContextTrust,
    pub sensitivity: ContextSensitivity,
    pub dependencies: Vec<ContextItemId>,
    pub pin_owners: Vec<u64>,
    pub payload: Vec<u8>,
}

impl ContextItem {
    pub fn logical_bytes(&self) -> u64 {
        CONTEXT_METADATA_BYTES
            .saturating_add((self.dependencies.len() as u64).saturating_mul(8))
            .saturating_add((self.pin_owners.len() as u64).saturating_mul(8))
            .saturating_add(self.payload.len() as u64)
    }

    pub fn is_expired(&self, now_ns: u64) -> bool {
        self.expires_at_ns.is_some_and(|expires| now_ns >= expires)
    }

    pub fn is_pinned(&self) -> bool {
        !self.pin_owners.is_empty()
    }

    pub fn visible_to(&self, requester: ContextScope) -> bool {
        self.scope.visible_to(requester, self.sensitivity)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, serde::Deserialize))]
pub struct ContextInsert {
    pub category: ContextCategory,
    pub scope: ContextScope,
    pub source_id: u64,
    pub source_revision: u64,
    pub created_at_ns: u64,
    pub expires_at_ns: Option<u64>,
    pub relevance: u16,
    pub trust: ContextTrust,
    pub sensitivity: ContextSensitivity,
    pub dependencies: Vec<ContextItemId>,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, serde::Deserialize))]
pub struct ContextBudget {
    pub max_total_bytes: u64,
    pub max_working_bytes: u64,
    pub max_hot_bytes: u64,
    pub max_item_bytes: u32,
    pub max_items: u32,
    pub max_recent_items: u32,
    pub max_recent_bytes: u64,
    pub max_pins: u32,
    pub max_active_requests: u32,
    pub default_cache_ttl_ns: u64,
}

impl Default for ContextBudget {
    fn default() -> Self {
        Self {
            max_total_bytes: 256 * 1024,
            max_working_bytes: 96 * 1024,
            max_hot_bytes: 128 * 1024,
            max_item_bytes: 16 * 1024,
            max_items: 128,
            max_recent_items: 16,
            max_recent_bytes: 32 * 1024,
            max_pins: 32,
            max_active_requests: 32,
            default_cache_ttl_ns: 300_000_000_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextError {
    InvalidRequest(&'static str),
    RequestNotActive,
    IdExhausted,
    ItemNotFound,
    Expired,
    PermissionDenied,
    BudgetExceeded,
    PinLimit,
    DependencyLimit,
    SecretCacheDenied,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContextStats {
    pub item_count: u32,
    pub working_bytes: u64,
    pub hot_bytes: u64,
    pub total_bytes: u64,
    pub pinned_items: u32,
    pub pin_count: u32,
    pub recent_items: u32,
    pub evictions: u64,
    pub expirations: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub invalidations: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContextSelection {
    pub ids: Vec<ContextItemId>,
    pub total_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct ContextManager {
    budget: ContextBudget,
    next_id: u64,
    items: Vec<ContextItem>,
    active_requests: Vec<u64>,
    stats: ContextStats,
}

impl ContextManager {
    pub fn new(budget: ContextBudget) -> Self {
        Self {
            budget,
            next_id: 1,
            items: Vec::new(),
            active_requests: Vec::new(),
            stats: ContextStats::default(),
        }
    }

    pub fn budget(&self) -> &ContextBudget {
        &self.budget
    }

    pub fn begin_request(&mut self, request_id: u64) -> Result<(), ContextError> {
        if request_id == 0 {
            return Err(ContextError::InvalidRequest("request id"));
        }
        if self.active_requests.contains(&request_id) {
            return Ok(());
        }
        if self.active_requests.len() as u32 >= self.budget.max_active_requests {
            return Err(ContextError::BudgetExceeded);
        }
        self.active_requests.push(request_id);
        Ok(())
    }

    pub fn insert(&mut self, mut input: ContextInsert) -> Result<ContextItemId, ContextError> {
        if input.payload.len() as u32 > self.budget.max_item_bytes {
            return Err(ContextError::BudgetExceeded);
        }
        if input.dependencies.len() > MAX_CONTEXT_DEPENDENCIES {
            return Err(ContextError::DependencyLimit);
        }
        if matches!(input.sensitivity, ContextSensitivity::Secret) && input.category.is_cache() {
            return Err(ContextError::SecretCacheDenied);
        }
        if input.category.is_cache() && input.expires_at_ns.is_none() {
            input.expires_at_ns = Some(
                input
                    .created_at_ns
                    .saturating_add(self.budget.default_cache_ttl_ns),
            );
        }
        self.expire(input.created_at_ns);
        if self.next_id == 0 {
            return Err(ContextError::IdExhausted);
        }
        let id = ContextItemId(self.next_id);
        self.next_id = self.next_id.checked_add(1).unwrap_or(0);
        let item = ContextItem {
            id,
            category: input.category,
            scope: input.scope,
            source_id: input.source_id,
            source_revision: input.source_revision,
            created_at_ns: input.created_at_ns,
            last_access_ns: input.created_at_ns,
            expires_at_ns: input.expires_at_ns,
            relevance: input.relevance,
            trust: input.trust,
            sensitivity: input.sensitivity,
            dependencies: input.dependencies,
            pin_owners: Vec::new(),
            payload: input.payload,
        };
        let needed = item.logical_bytes();
        self.make_room(needed, item.category, item.id)?;
        self.items.push(item);
        self.enforce_recent_window();
        self.refresh_stats();
        Ok(id)
    }

    pub fn get(
        &mut self,
        id: ContextItemId,
        requester: ContextScope,
        now_ns: u64,
    ) -> Result<ContextItem, ContextError> {
        let index = self.index_of(id).ok_or(ContextError::ItemNotFound)?;
        let item = &self.items[index];
        if !item.visible_to(requester) {
            return Err(ContextError::PermissionDenied);
        }
        if item.is_expired(now_ns) {
            if !item.is_pinned() {
                self.items.remove(index);
                self.stats.expirations = self.stats.expirations.saturating_add(1);
                self.refresh_stats();
            }
            self.stats.cache_misses = self.stats.cache_misses.saturating_add(1);
            return Err(ContextError::Expired);
        }
        let item = &mut self.items[index];
        item.last_access_ns = now_ns;
        if item.category.is_cache() {
            self.stats.cache_hits = self.stats.cache_hits.saturating_add(1);
        }
        Ok(item.clone())
    }

    pub fn select_for_goal(
        &mut self,
        goal: ContextItemId,
        required: &[ContextItemId],
        requester: ContextScope,
        now_ns: u64,
        limit: usize,
    ) -> ContextSelection {
        self.expire(now_ns);
        let mut selected = Vec::new();
        selected.push(goal);
        selected.extend(required.iter().copied().take(MAX_CONTEXT_DEPENDENCIES));

        let mut cursor = 0;
        while cursor < selected.len() && selected.len() <= MAX_CONTEXT_DEPENDENCIES * 2 {
            let id = selected[cursor];
            if let Some(item) = self.items.iter().find(|item| item.id == id) {
                for dependency in &item.dependencies {
                    if !selected.contains(dependency) {
                        selected.push(*dependency);
                    }
                }
            }
            cursor += 1;
        }

        let mut candidates: Vec<(usize, bool, u16, u64, ContextItemId)> = Vec::new();
        for (index, item) in self.items.iter().enumerate() {
            if item.is_expired(now_ns) || !item.visible_to(requester) {
                continue;
            }
            let related = selected.contains(&item.id)
                || item.dependencies.iter().any(|dep| selected.contains(dep));
            if related || item.is_pinned() {
                candidates.push((
                    index,
                    item.is_pinned(),
                    item.relevance,
                    item.last_access_ns,
                    item.id,
                ));
            }
        }
        candidates.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then(b.2.cmp(&a.2))
                .then(b.3.cmp(&a.3))
                .then(a.4.cmp(&b.4))
        });
        let mut selection = ContextSelection::default();
        for (index, _, _, _, id) in candidates.into_iter().take(limit) {
            if let Some(item) = self.items.get_mut(index) {
                item.last_access_ns = now_ns;
                selection.total_bytes = selection.total_bytes.saturating_add(item.logical_bytes());
                selection.ids.push(id);
            }
        }
        selection
    }

    pub fn pin(
        &mut self,
        id: ContextItemId,
        request_id: u64,
        requester: ContextScope,
    ) -> Result<(), ContextError> {
        if request_id == 0 {
            return Err(ContextError::InvalidRequest("request id"));
        }
        if !self.active_requests.contains(&request_id) {
            return Err(ContextError::RequestNotActive);
        }
        let index = self.index_of(id).ok_or(ContextError::ItemNotFound)?;
        if !self.items[index].visible_to(requester) {
            return Err(ContextError::PermissionDenied);
        }
        if self.items[index].pin_owners.contains(&request_id) {
            return Ok(());
        }
        if self.stats.pin_count >= self.budget.max_pins {
            return Err(ContextError::PinLimit);
        }
        if self.items[index].pin_owners.len() >= MAX_CONTEXT_PINS_PER_ITEM {
            return Err(ContextError::PinLimit);
        }
        self.items[index].pin_owners.push(request_id);
        self.refresh_stats();
        Ok(())
    }

    pub fn unpin(&mut self, id: ContextItemId, request_id: u64) -> Result<(), ContextError> {
        let index = self.index_of(id).ok_or(ContextError::ItemNotFound)?;
        let owners = &mut self.items[index].pin_owners;
        let Some(position) = owners.iter().position(|owner| *owner == request_id) else {
            return Err(ContextError::InvalidRequest("pin lease"));
        };
        owners.remove(position);
        self.refresh_stats();
        Ok(())
    }

    pub fn finish_request(&mut self, request_id: u64) {
        for item in &mut self.items {
            item.pin_owners.retain(|owner| *owner != request_id);
        }
        let removed: Vec<ContextItemId> = self
            .items
            .iter()
            .filter(|item| item.scope.request_id == Some(request_id))
            .map(|item| item.id)
            .collect();
        self.items.retain(|item| {
            item.scope.request_id != Some(request_id)
                && !item
                    .dependencies
                    .iter()
                    .any(|dependency| removed.iter().any(|id| id == dependency))
        });
        self.active_requests.retain(|active| *active != request_id);
        self.refresh_stats();
    }

    /// Cancellation and disconnect use the same cleanup path as completion.
    pub fn cancel_request(&mut self, request_id: u64) {
        self.finish_request(request_id);
    }

    /// Alias used by transports when a client disappears before publication.
    pub fn disconnect_request(&mut self, request_id: u64) {
        self.finish_request(request_id);
    }

    pub fn expire(&mut self, now_ns: u64) {
        let before = self.items.len();
        self.items
            .retain(|item| !item.is_expired(now_ns) || item.is_pinned());
        self.stats.expirations = self
            .stats
            .expirations
            .saturating_add(before.saturating_sub(self.items.len()) as u64);
        self.refresh_stats();
    }

    pub fn invalidate_source(&mut self, source_id: u64, current_revision: Option<u64>) -> u32 {
        let before = self.items.len();
        self.items.retain(|item| {
            if item.source_id != source_id {
                return true;
            }
            match current_revision {
                Some(revision) => item.source_revision == revision,
                None => false,
            }
        });
        let removed = before.saturating_sub(self.items.len()) as u32;
        self.stats.invalidations = self.stats.invalidations.saturating_add(removed as u64);
        self.refresh_stats();
        removed
    }

    pub fn forget_user(&mut self, user_id: u64) -> u32 {
        let before = self.items.len();
        self.items
            .retain(|item| item.scope.user_id != Some(user_id));
        let removed = before.saturating_sub(self.items.len()) as u32;
        self.stats.invalidations = self.stats.invalidations.saturating_add(removed as u64);
        self.refresh_stats();
        removed
    }

    pub fn stats(&self) -> ContextStats {
        self.stats
    }

    pub fn contains(&self, id: ContextItemId) -> bool {
        self.index_of(id).is_some()
    }

    fn index_of(&self, id: ContextItemId) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    fn make_room(
        &mut self,
        needed: u64,
        category: ContextCategory,
        incoming_id: ContextItemId,
    ) -> Result<(), ContextError> {
        loop {
            self.refresh_stats();
            let over_total =
                self.stats.total_bytes.saturating_add(needed) > self.budget.max_total_bytes;
            let over_working = category.is_working()
                && self.stats.working_bytes.saturating_add(needed) > self.budget.max_working_bytes;
            let over_hot = category.is_hot()
                && self.stats.hot_bytes.saturating_add(needed) > self.budget.max_hot_bytes;
            let over_count = self.items.len() as u32 >= self.budget.max_items;
            if !(over_total || over_working || over_hot || over_count) {
                return Ok(());
            }
            let Some(index) = self.eviction_candidate(incoming_id) else {
                return Err(ContextError::BudgetExceeded);
            };
            self.items.remove(index);
            self.stats.evictions = self.stats.evictions.saturating_add(1);
        }
    }

    fn eviction_candidate(&self, incoming_id: ContextItemId) -> Option<usize> {
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.id != incoming_id && !item.is_pinned())
            .filter(|(_, item)| !matches!(item.trust, ContextTrust::Authoritative))
            .min_by(|(_, left), (_, right)| {
                eviction_rank(left)
                    .cmp(&eviction_rank(right))
                    .then(left.relevance.cmp(&right.relevance))
                    .then(left.last_access_ns.cmp(&right.last_access_ns))
                    .then(left.id.cmp(&right.id))
            })
            .map(|(index, _)| index)
    }

    fn enforce_recent_window(&mut self) {
        loop {
            let recent_count = self
                .items
                .iter()
                .filter(|item| item.category.is_recent())
                .count() as u32;
            let recent_bytes = self
                .items
                .iter()
                .filter(|item| item.category.is_recent())
                .map(ContextItem::logical_bytes)
                .fold(0u64, u64::saturating_add);
            if recent_count <= self.budget.max_recent_items
                && recent_bytes <= self.budget.max_recent_bytes
            {
                return;
            }
            let candidate = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| item.category.is_recent() && !item.is_pinned())
                .min_by(|(_, left), (_, right)| {
                    left.last_access_ns
                        .cmp(&right.last_access_ns)
                        .then(left.relevance.cmp(&right.relevance))
                })
                .map(|(index, _)| index);
            let Some(index) = candidate else { return };
            self.items.remove(index);
            self.stats.evictions = self.stats.evictions.saturating_add(1);
        }
    }

    fn refresh_stats(&mut self) {
        let mut stats = ContextStats::default();
        stats.item_count = self.items.len() as u32;
        for item in &self.items {
            let bytes = item.logical_bytes();
            stats.total_bytes = stats.total_bytes.saturating_add(bytes);
            if item.category.is_working() {
                stats.working_bytes = stats.working_bytes.saturating_add(bytes);
            } else {
                stats.hot_bytes = stats.hot_bytes.saturating_add(bytes);
            }
            if item.category.is_recent() {
                stats.recent_items = stats.recent_items.saturating_add(1);
            }
            if item.is_pinned() {
                stats.pinned_items = stats.pinned_items.saturating_add(1);
                stats.pin_count = stats.pin_count.saturating_add(item.pin_owners.len() as u32);
            }
        }
        stats.evictions = self.stats.evictions;
        stats.expirations = self.stats.expirations;
        stats.cache_hits = self.stats.cache_hits;
        stats.cache_misses = self.stats.cache_misses;
        stats.invalidations = self.stats.invalidations;
        self.stats = stats;
    }
}

fn eviction_rank(item: &ContextItem) -> u8 {
    if item.category.is_cache() {
        0
    } else if item.category.is_recent() {
        1
    } else if matches!(item.trust, ContextTrust::Temporary | ContextTrust::Inferred) {
        2
    } else {
        3
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextCacheKey(String);

impl ContextCacheKey {
    pub fn new(
        category: ContextCategory,
        owner_id: u64,
        scope_id: u64,
        object_id: u64,
        source_revision: u64,
    ) -> Option<Self> {
        let value = alloc::format!(
            "owl.ctx.v1:{}:{:x}:{:x}:{:x}:{:x}",
            category as u8,
            owner_id,
            scope_id,
            object_id,
            source_revision
        );
        if value.len() > MAX_CACHE_KEY_BYTES {
            return None;
        }
        Some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(request: u64) -> ContextScope {
        ContextScope::request(request, 7)
    }

    fn insert(category: ContextCategory, request: u64, payload: &[u8]) -> ContextInsert {
        ContextInsert {
            category,
            scope: scope(request),
            source_id: 10,
            source_revision: 1,
            created_at_ns: 1,
            expires_at_ns: None,
            relevance: 500,
            trust: if category.is_working() {
                ContextTrust::UserProvided
            } else {
                ContextTrust::Cached
            },
            sensitivity: ContextSensitivity::Session,
            dependencies: Vec::new(),
            payload: payload.to_vec(),
        }
    }

    #[test]
    fn goal_selection_keeps_dependency_and_pin() {
        let mut manager = ContextManager::new(ContextBudget::default());
        manager.begin_request(1).unwrap();
        let goal = manager
            .insert(insert(ContextCategory::Goal, 1, b"goal"))
            .unwrap();
        let mut premise = insert(ContextCategory::Premise, 1, b"premise");
        premise.dependencies.push(goal);
        let premise_id = manager.insert(premise).unwrap();
        manager.pin(premise_id, 1, scope(1)).unwrap();
        let selected = manager.select_for_goal(goal, &[], scope(1), 2, 8);
        assert!(selected.ids.contains(&goal));
        assert!(selected.ids.contains(&premise_id));
    }

    #[test]
    fn goal_selection_follows_goal_dependencies() {
        let mut manager = ContextManager::new(ContextBudget::default());
        manager.begin_request(1).unwrap();
        let premise = manager
            .insert(insert(ContextCategory::Premise, 1, b"premise"))
            .unwrap();
        let mut goal_input = insert(ContextCategory::Goal, 1, b"goal");
        goal_input.dependencies.push(premise);
        let goal = manager.insert(goal_input).unwrap();
        let selected = manager.select_for_goal(goal, &[], scope(1), 2, 8);
        assert!(selected.ids.contains(&goal));
        assert!(selected.ids.contains(&premise));
    }

    #[test]
    fn cache_eviction_is_bounded_and_working_state_survives_when_pinned() {
        let budget = ContextBudget {
            max_total_bytes: 220,
            max_working_bytes: 220,
            max_hot_bytes: 220,
            max_item_bytes: 64,
            max_items: 8,
            ..ContextBudget::default()
        };
        let mut manager = ContextManager::new(budget);
        manager.begin_request(1).unwrap();
        let goal = manager
            .insert(insert(ContextCategory::Goal, 1, b"goal"))
            .unwrap();
        manager.pin(goal, 1, scope(1)).unwrap();
        for _ in 0..8 {
            let _ = manager.insert(insert(ContextCategory::CachedClaim, 1, &[1; 32]));
        }
        assert!(manager.contains(goal));
        assert!(manager.stats().total_bytes <= manager.budget().max_total_bytes);
    }

    #[test]
    fn finish_request_releases_pins_and_request_items() {
        let mut manager = ContextManager::new(ContextBudget::default());
        manager.begin_request(3).unwrap();
        let id = manager
            .insert(insert(ContextCategory::Premise, 3, b"x"))
            .unwrap();
        manager.pin(id, 3, scope(3)).unwrap();
        manager.finish_request(3);
        assert!(!manager.contains(id));
        assert_eq!(manager.stats().pin_count, 0);
    }

    #[test]
    fn pin_requires_an_active_request() {
        let mut manager = ContextManager::new(ContextBudget::default());
        let id = manager
            .insert(insert(ContextCategory::Premise, 3, b"x"))
            .unwrap();
        assert_eq!(
            manager.pin(id, 3, scope(3)),
            Err(ContextError::RequestNotActive)
        );
    }

    #[test]
    fn revision_invalidation_and_forget_remove_warm_entries() {
        let mut manager = ContextManager::new(ContextBudget::default());
        manager.begin_request(1).unwrap();
        let id = manager
            .insert(insert(ContextCategory::CachedClaim, 1, b"claim"))
            .unwrap();
        assert_eq!(manager.invalidate_source(10, Some(2)), 1);
        assert!(!manager.contains(id));
        let mut private = insert(ContextCategory::RecentReference, 1, b"private");
        private.scope = ContextScope::session(4, 42, 42);
        let private_id = manager.insert(private).unwrap();
        assert_eq!(manager.forget_user(42), 1);
        assert!(!manager.contains(private_id));
    }

    #[test]
    fn expired_cache_is_not_recalled() {
        let mut manager = ContextManager::new(ContextBudget::default());
        let mut item = insert(ContextCategory::CachedClaim, 1, b"claim");
        item.expires_at_ns = Some(5);
        let id = manager.insert(item).unwrap();
        assert_eq!(manager.get(id, scope(1), 5), Err(ContextError::Expired));
        assert!(!manager.contains(id));
    }

    #[test]
    fn secret_cache_admission_is_rejected() {
        let mut manager = ContextManager::new(ContextBudget::default());
        let mut item = insert(ContextCategory::CachedClaim, 1, b"secret");
        item.sensitivity = ContextSensitivity::Secret;
        assert_eq!(manager.insert(item), Err(ContextError::SecretCacheDenied));
    }

    #[test]
    fn cache_key_is_versioned_and_bounded() {
        let key = ContextCacheKey::new(ContextCategory::CachedClaim, 7, 8, 9, 3).unwrap();
        assert!(key.as_str().starts_with("owl.ctx.v1:"));
        assert!(key.as_str().len() <= MAX_CACHE_KEY_BYTES);
    }

    #[test]
    fn recent_window_is_bounded_by_count() {
        let budget = ContextBudget {
            max_recent_items: 3,
            max_recent_bytes: 4096,
            ..ContextBudget::default()
        };
        let mut manager = ContextManager::new(budget);
        for index in 0..20 {
            let mut item = insert(ContextCategory::RecentReference, 1, &[index as u8; 8]);
            item.created_at_ns = index;
            let _ = manager.insert(item);
        }
        assert!(manager.stats().recent_items <= 3);
    }

    #[test]
    fn recent_window_eviction_removes_one_item_per_iteration() {
        let budget = ContextBudget {
            max_recent_items: 2,
            max_recent_bytes: 4096,
            ..ContextBudget::default()
        };
        let mut manager = ContextManager::new(budget);
        for index in 0..4 {
            let mut item = insert(ContextCategory::RecentReference, 1, &[index as u8]);
            item.created_at_ns = index;
            manager.insert(item).unwrap();
        }
        assert_eq!(manager.stats().recent_items, 2);
        assert_eq!(manager.stats().item_count, 2);
    }

    #[test]
    fn long_recent_sequence_stays_within_active_budget() {
        let mut manager = ContextManager::new(ContextBudget::default());
        for index in 0..10_000u64 {
            let mut item = insert(ContextCategory::RecentReference, 1, &[index as u8; 8]);
            item.created_at_ns = index;
            let _ = manager.insert(item);
        }
        let stats = manager.stats();
        assert!(stats.total_bytes <= manager.budget().max_total_bytes);
        assert!(stats.recent_items <= manager.budget().max_recent_items);
        assert!(stats.item_count <= manager.budget().max_items);
    }

    #[test]
    fn cross_scope_lookup_is_denied() {
        let mut manager = ContextManager::new(ContextBudget::default());
        let mut item = insert(ContextCategory::CachedClaim, 1, b"private");
        item.scope = ContextScope::session(9, 42, 42);
        let id = manager.insert(item).unwrap();
        assert_eq!(
            manager.get(id, ContextScope::session(9, 43, 43), 2),
            Err(ContextError::PermissionDenied)
        );
    }
}
