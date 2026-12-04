//! RULES-2 local evaluator limits. Not a process/global allocator or distributed
//! quota. S1/S2 MUST charge BEFORE evaluator-owned allocations (IR, text copies,
//! regex compile/cache, result plan) and instrument actual traversals/scans.
//! Account retained compiled/cache memory in every evaluation's starting budget;
//! no per-pattern reset, refund or hidden unbounded retained regex cache.
use serde::Serialize;
use std::time::{Duration, Instant};

pub(crate) const LIMITS_VERSION: u64 = 2;
pub(crate) const MAX_INGRESS_BYTES: usize = 65_536;
pub(crate) const MAX_RULE_BYTES: usize = 32_768;
pub(crate) const MAX_TEXT_BYTES: usize = 4_096;
pub(crate) const MAX_AST_NODES: usize = 128;
pub(crate) const MAX_AST_DEPTH: usize = 8;
pub(crate) const MAX_SCHEMA_ACTIONS: usize = 16;
pub(crate) const MAX_RULE_BATCH: usize = 16;
pub(crate) const MAX_PATTERN_BYTES: usize = 256;
pub(crate) const MAX_IN_ITEMS: usize = 32;
pub(crate) const MAX_IN_ITEM_SCALARS: usize = 128;
pub(crate) const MAX_COMPUTE_UNITS: u64 = 10_000;
pub(crate) const MAX_EVAL_TIME: Duration = Duration::from_millis(10);
pub(crate) const MAX_ALLOCATION_BYTES: usize = 1_048_576;
/// Distinct from schema action-list16; no truncation of a larger active plan.
pub(crate) const MAX_ACTIVE_PLAN_INTENTS: usize = 8;
pub(crate) const MAX_RESTRICT_SECONDS: u64 = 2_592_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum LimitError {
    IngressBytes,
    RuleBytes,
    TextBytes,
    Nodes,
    Depth,
    Actions,
    Batch,
    PatternBytes,
    List,
    Units,
    Deadline,
    Allocation,
    ActivePlan,
}
impl std::fmt::Display for LimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RULES_LIMIT:{self:?}")
    }
}
impl std::error::Error for LimitError {}
pub(crate) type LimitResult<T> = Result<T, LimitError>;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct BudgetStats {
    pub(crate) compute_units: u64,
    pub(crate) allocation_bytes: usize,
    pub(crate) elapsed_micros: u64,
}
/// Server monotonic clock and private counters; no caller-supplied budget flags,
/// status, deadline, limitsVersion override or public counter reset.
pub(crate) struct Budget {
    started: Instant,
    units: u64,
    allocated: usize,
    failed: Option<LimitError>,
}
impl Default for Budget {
    fn default() -> Self {
        Self::new()
    }
}
impl Budget {
    pub(crate) fn new() -> Self {
        Self {
            started: Instant::now(),
            units: 0,
            allocated: 0,
            failed: None,
        }
    }
    fn fail<T>(&mut self, error: LimitError) -> LimitResult<T> {
        self.failed = Some(error);
        Err(error)
    }
    /// Call around actual regex execution and before releasing any plan/result.
    pub(crate) fn checkpoint(&mut self) -> LimitResult<()> {
        if let Some(error) = self.failed {
            return Err(error);
        }
        if self.started.elapsed() >= MAX_EVAL_TIME {
            return self.fail(LimitError::Deadline);
        }
        Ok(())
    }
    pub(crate) fn spend(&mut self, units: u64) -> LimitResult<()> {
        self.checkpoint()?;
        let next = match self.units.checked_add(units) {
            Some(next) if next <= MAX_COMPUTE_UNITS => next,
            _ => return self.fail(LimitError::Units),
        };
        self.units = next;
        Ok(())
    }
    /// Conservative aggregate evaluator-owned allocated/retained bytes. Charges
    /// are never refunded inside an evaluation; failure poisons the entire plan.
    pub(crate) fn allocate(&mut self, bytes: usize) -> LimitResult<()> {
        self.checkpoint()?;
        let next = match self.allocated.checked_add(bytes) {
            Some(next) if next <= MAX_ALLOCATION_BYTES => next,
            _ => return self.fail(LimitError::Allocation),
        };
        self.allocated = next;
        Ok(())
    }
    pub(crate) fn stats(&self) -> BudgetStats {
        BudgetStats {
            compute_units: self.units,
            allocation_bytes: self.allocated,
            elapsed_micros: self.started.elapsed().as_micros().min(u64::MAX as u128) as u64,
        }
    }
    pub(crate) fn finish(mut self) -> LimitResult<BudgetStats> {
        self.checkpoint()?;
        Ok(self.stats())
    }
}

pub(crate) fn check_ingress(bytes: usize) -> LimitResult<()> {
    if bytes > MAX_INGRESS_BYTES {
        Err(LimitError::IngressBytes)
    } else {
        Ok(())
    }
}
pub(crate) fn check_rule_bytes(bytes: usize) -> LimitResult<()> {
    if bytes > MAX_RULE_BYTES {
        Err(LimitError::RuleBytes)
    } else {
        Ok(())
    }
}
pub(crate) fn check_text(text: &str) -> LimitResult<()> {
    if text.len() > MAX_TEXT_BYTES {
        Err(LimitError::TextBytes)
    } else {
        Ok(())
    }
}
pub(crate) fn check_pattern(pattern: &str) -> LimitResult<()> {
    if pattern.len() > MAX_PATTERN_BYTES {
        Err(LimitError::PatternBytes)
    } else {
        Ok(())
    }
}
pub(crate) fn check_batch(count: usize) -> LimitResult<()> {
    if count > MAX_RULE_BATCH {
        Err(LimitError::Batch)
    } else {
        Ok(())
    }
}
pub(crate) fn check_schema_actions(count: usize) -> LimitResult<()> {
    if !(1..=MAX_SCHEMA_ACTIONS).contains(&count) {
        Err(LimitError::Actions)
    } else {
        Ok(())
    }
}
pub(crate) fn check_active_plan(count: usize) -> LimitResult<()> {
    if count > MAX_ACTIVE_PLAN_INTENTS {
        Err(LimitError::ActivePlan)
    } else {
        Ok(())
    }
}
/// Root starts at depth1; include ALL logical and leaf nodes, not just operators.
pub(crate) fn visit_node(count: &mut usize, depth: usize) -> LimitResult<()> {
    if depth == 0 || depth > MAX_AST_DEPTH {
        return Err(LimitError::Depth);
    }
    *count = count.checked_add(1).ok_or(LimitError::Nodes)?;
    if *count > MAX_AST_NODES {
        return Err(LimitError::Nodes);
    }
    Ok(())
}
/// Unicode scalar count, not byte count; exact case-sensitive uniqueness.
pub(crate) fn check_in_list(items: &[String]) -> LimitResult<()> {
    if !(1..=MAX_IN_ITEMS).contains(&items.len()) {
        return Err(LimitError::List);
    }
    for (index, item) in items.iter().enumerate() {
        if item.chars().count() > MAX_IN_ITEM_SCALARS || items[..index].contains(item) {
            return Err(LimitError::List);
        }
    }
    Ok(())
}
