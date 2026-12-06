//! Unified DOC-P04 server readiness predicate (Genesis vs PostCold),
//! shared operational exit codes, process modes, and POSIX SIGTERM/SIGINT
//! graceful drain coordinator for DEV-23 `core_ops`.
#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    os::raw::c_int,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// Success / clean SIGTERM or SIGINT shutdown.
pub const EXIT_OK: i32 = 0;
/// Usage / malformed CLI arguments (never echo paths or secrets).
pub const EXIT_USAGE: i32 = 64;
/// Unavailable required dependency (DB connect, socket, secret/verifier).
pub const EXIT_UNAVAILABLE: i32 = 69;
/// Internal software invariant failure.
pub const EXIT_SOFTWARE: i32 = 70;
/// Lock contention / migration lock / shutdown drain timeout.
pub const EXIT_TEMPFAIL: i32 = 75;
/// Config, release manifest/trust/signature, compatibility, or authority invalid.
pub const EXIT_CONFIG: i32 = 78;

/// Maximum permitted absolute DB clock skew in seconds (`abs <= 2`).
pub const MAX_CLOCK_SKEW_SECS: i64 = 2;
/// Default graceful shutdown drain budget in seconds.
pub const DEFAULT_DRAIN_BUDGET_SECS: u64 = 30;

const POSIX_SIGINT: c_int = 2;
const POSIX_SIGTERM: c_int = 15;
const SIG_ERR: usize = usize::MAX;

static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);
static LAST_SHUTDOWN_SIGNAL: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" {
    fn signal(sig: c_int, handler: usize) -> usize;
}

extern "C" fn handle_shutdown_signal(sig: c_int) {
    // Async-signal-safe: lock-free atomic stores only.
    LAST_SHUTDOWN_SIGNAL.store(sig, Ordering::SeqCst);
    SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);
}

/// Registers POSIX `SIGTERM (15)` and `SIGINT (2)` handlers setting
/// `SHUTDOWN_REQUESTED`. Uses raw POSIX `signal(2)` without `tokio::signal`.
#[allow(clippy::fn_to_numeric_cast)]
pub fn install_shutdown_handlers() -> Result<(), i32> {
    let handler_fn: extern "C" fn(c_int) = handle_shutdown_signal;
    let handler_addr = handler_fn as usize;
    // SAFETY: `handle_shutdown_signal` is an `extern "C"` function performing
    // only async-signal-safe lock-free atomic stores.
    unsafe {
        if signal(POSIX_SIGTERM, handler_addr) == SIG_ERR {
            return Err(POSIX_SIGTERM);
        }
        if signal(POSIX_SIGINT, handler_addr) == SIG_ERR {
            return Err(POSIX_SIGINT);
        }
    }
    Ok(())
}

/// Returns `true` if POSIX `SIGTERM` or `SIGINT` has been received.
pub fn shutdown_signal_received() -> bool {
    SHUTDOWN_REQUESTED.load(Ordering::SeqCst)
}

/// Returns the last received POSIX shutdown signal number, if any.
pub fn last_shutdown_signal() -> Option<i32> {
    let sig = LAST_SHUTDOWN_SIGNAL.load(Ordering::SeqCst);
    if sig == 0 { None } else { Some(sig) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessMode {
    Ingress,
    Worker,
    All,
}

impl ProcessMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ingress => "ingress",
            Self::Worker => "worker",
            Self::All => "all",
        }
    }

    pub fn parse_cli(value: &str) -> Option<Self> {
        match value {
            "ingress" => Some(Self::Ingress),
            "worker" => Some(Self::Worker),
            "all" => Some(Self::All),
            _ => None,
        }
    }

    pub fn allows_ingress(self) -> bool {
        matches!(self, Self::Ingress | Self::All)
    }

    pub fn allows_worker(self) -> bool {
        matches!(self, Self::Worker | Self::All)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdmissionSurface {
    ProductStartup,
    ProductIngress,
    WorkerAdmission,
    OpEntry,
    BootstrapAdmission,
}

impl AdmissionSurface {
    pub const ALL: [AdmissionSurface; 5] = [
        Self::ProductStartup,
        Self::ProductIngress,
        Self::WorkerAdmission,
        Self::OpEntry,
        Self::BootstrapAdmission,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProductStartup => "ProductStartup",
            Self::ProductIngress => "ProductIngress",
            Self::WorkerAdmission => "WorkerAdmission",
            Self::OpEntry => "OpEntry",
            Self::BootstrapAdmission => "BootstrapAdmission",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecoveryMode {
    #[default]
    #[serde(alias = "Normal")]
    Normal,
    #[serde(alias = "RestoreLocked")]
    RestoreLocked,
    #[serde(alias = "ReopenPending")]
    ReopenPending,
}

impl RecoveryMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::RestoreLocked => "RESTORE_LOCKED",
            Self::ReopenPending => "REOPEN_PENDING",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoverySnapshot {
    pub state: RecoveryMode,
    pub generation: u64,
    pub fence: u64,
    pub case_id: Option<String>,
    pub lease_id: Option<String>,
    pub cold_restore_ever_started: bool,
    pub all_mandatory_targets_verified: bool,
    pub completed_case_stored: bool,
    pub final_receipt_fence_matches: bool,
    pub valid_recovery_ready_ack_generation: Option<u64>,
    pub privacy_and_unknown_barriers_clear: bool,
}

impl RecoverySnapshot {
    /// Clean never-restored Genesis recovery state (requires no `RecoveryReadyAck`).
    pub fn genesis() -> Self {
        Self {
            state: RecoveryMode::Normal,
            generation: 0,
            fence: 0,
            case_id: None,
            lease_id: None,
            cold_restore_ever_started: false,
            all_mandatory_targets_verified: false,
            completed_case_stored: false,
            final_receipt_fence_matches: false,
            valid_recovery_ready_ack_generation: None,
            privacy_and_unknown_barriers_clear: true,
        }
    }

    /// Fail-closed snapshot used when authoritative recovery control state,
    /// recovery trust registry, or live DB consistency verification fails or
    /// is unavailable (`B23-02`).
    pub fn unverified_fail_closed() -> Self {
        Self {
            state: RecoveryMode::RestoreLocked,
            generation: 0,
            fence: 0,
            case_id: None,
            lease_id: None,
            cold_restore_ever_started: true,
            all_mandatory_targets_verified: false,
            completed_case_stored: false,
            final_receipt_fence_matches: false,
            valid_recovery_ready_ack_generation: None,
            privacy_and_unknown_barriers_clear: false,
        }
    }

    /// True when this snapshot represents an unverified/missing fail-closed
    /// recovery control state produced by `unverified_fail_closed()`.
    pub fn is_unverified_fail_closed(&self) -> bool {
        self.state == RecoveryMode::RestoreLocked
            && self.generation == 0
            && self.fence == 0
            && self.case_id.is_none()
            && self.lease_id.is_none()
            && self.cold_restore_ever_started
            && !self.all_mandatory_targets_verified
            && !self.completed_case_stored
            && !self.final_receipt_fence_matches
            && self.valid_recovery_ready_ack_generation.is_none()
            && !self.privacy_and_unknown_barriers_clear
    }

    /// DOC-P04 strict Genesis predicate: `Normal && generation == 0 && fence == 0
    /// && case_id.is_none() && lease_id.is_none() && !cold_restore_ever_started`
    /// with zero contradictory post-cold flags or ACKs.
    pub fn is_genesis(&self) -> bool {
        self.state == RecoveryMode::Normal
            && self.generation == 0
            && self.fence == 0
            && self.case_id.is_none()
            && self.lease_id.is_none()
            && !self.cold_restore_ever_started
            && !self.all_mandatory_targets_verified
            && !self.completed_case_stored
            && !self.final_receipt_fence_matches
            && self.valid_recovery_ready_ack_generation.is_none()
    }

    /// True whenever any cold restore or non-genesis recovery history exists.
    pub fn is_post_cold(&self) -> bool {
        !self.is_genesis()
    }
}

impl Default for RecoverySnapshot {
    fn default() -> Self {
        Self::genesis()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadinessInputs {
    pub config_valid: bool,
    pub cli_mode_matches_config: bool,
    pub release_verified: bool,
    pub secrets_resolved: bool,
    pub db_connected: bool,
    pub schema_compatible: bool,
    pub db_clock_skew_secs: i64,
    pub draining: bool,
    pub recovery: RecoverySnapshot,
    pub external_effects_enabled: bool,
}

impl ReadinessInputs {
    /// Fail-closed inputs used when authoritative readiness inputs cannot be
    /// loaded or verified.
    pub fn fail_closed() -> Self {
        Self {
            config_valid: false,
            cli_mode_matches_config: false,
            release_verified: false,
            secrets_resolved: false,
            db_connected: false,
            schema_compatible: false,
            db_clock_skew_secs: 0,
            draining: false,
            recovery: RecoverySnapshot::unverified_fail_closed(),
            external_effects_enabled: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadinessVerdict {
    pub ready: bool,
    pub status: String,
    pub surface: AdmissionSurface,
    pub post_cold: bool,
    pub external_effects_enabled: bool,
    pub codes: Vec<String>,
}

/// Unified fail-closed DOC-P04 readiness predicate applied across all five
/// admission surfaces (`ProductStartup`, `ProductIngress`, `WorkerAdmission`,
/// `OpEntry`, `BootstrapAdmission`). Emits safe closed diagnostic codes only
/// (never secrets, DSNs, or filesystem paths).
pub fn evaluate_readiness(
    inputs: &ReadinessInputs,
    surface: AdmissionSurface,
) -> ReadinessVerdict {
    let post_cold = inputs.recovery.is_post_cold();

    if inputs.draining {
        return ReadinessVerdict {
            ready: false,
            status: "NOT_READY".to_owned(),
            surface,
            post_cold,
            external_effects_enabled: inputs.external_effects_enabled,
            codes: vec!["SHUTTING_DOWN_DRAIN".to_owned()],
        };
    }

    let mut codes: Vec<String> = Vec::new();

    if !inputs.config_valid {
        codes.push("CONFIG_INVALID".to_owned());
    }
    if !inputs.cli_mode_matches_config {
        codes.push("PROCESS_MODE_MISMATCH".to_owned());
    }
    if !inputs.release_verified {
        codes.push("RELEASE_INVALID".to_owned());
    }
    if !inputs.secrets_resolved {
        codes.push("SECRET_UNAVAILABLE".to_owned());
    }
    if !inputs.db_connected {
        codes.push("STORAGE_UNAVAILABLE".to_owned());
    }
    if !inputs.schema_compatible {
        codes.push("SCHEMA_INCOMPATIBLE".to_owned());
    }
    if inputs.db_clock_skew_secs.unsigned_abs() > MAX_CLOCK_SKEW_SECS as u64 {
        codes.push("CLOCK_UNSAFE".to_owned());
    }

    if post_cold {
        let rec = &inputs.recovery;
        match rec.state {
            RecoveryMode::RestoreLocked | RecoveryMode::ReopenPending => {
                codes.push("RESTORE_BARRIER_CLOSED".to_owned());
                if rec.is_unverified_fail_closed() {
                    codes.push("RECOVERY_CONTROL_UNVERIFIED".to_owned());
                }
            }
            RecoveryMode::Normal => {
                if !rec.cold_restore_ever_started {
                    codes.push("RECOVERY_HISTORY_CONTRADICTION".to_owned());
                }
                if rec.fence == 0 {
                    codes.push("RESTORE_BARRIER_CLOSED".to_owned());
                    codes.push("RECOVERY_FENCE_INVALID".to_owned());
                }
                if rec.generation == 0 {
                    codes.push("RECOVERY_GENERATION_INVALID".to_owned());
                }
                if !rec.completed_case_stored || rec.case_id.as_deref().unwrap_or("").is_empty() {
                    codes.push("RECOVERY_CASE_INCOMPLETE".to_owned());
                }
                if !rec.all_mandatory_targets_verified {
                    codes.push("RECOVERY_TARGETS_UNVERIFIED".to_owned());
                }
                if !rec.final_receipt_fence_matches {
                    codes.push("RECOVERY_RECEIPT_FENCE_MISMATCH".to_owned());
                }
                if !rec.privacy_and_unknown_barriers_clear {
                    codes.push("RESTORE_WATERMARK_UNAVAILABLE".to_owned());
                }
                if rec.valid_recovery_ready_ack_generation != Some(rec.generation) {
                    codes.push("RECOVERY_READY_ACK_REQUIRED".to_owned());
                }
            }
        }
    }

    let ready = codes.is_empty();
    ReadinessVerdict {
        ready,
        status: if ready {
            "READY".to_owned()
        } else {
            "NOT_READY".to_owned()
        },
        surface,
        post_cold,
        external_effects_enabled: inputs.external_effects_enabled,
        codes,
    }
}

/// Evaluates the unified DOC-P04 predicate across all five admission surfaces.
pub fn evaluate_all_surfaces(inputs: &ReadinessInputs) -> Vec<ReadinessVerdict> {
    AdmissionSurface::ALL
        .iter()
        .map(|&surface| evaluate_readiness(inputs, surface))
        .collect()
}

/// RAII permit decrementing in-flight request count on drop.
pub struct RequestPermit<'a> {
    coordinator: &'a ShutdownCoordinator,
}

impl Drop for RequestPermit<'_> {
    fn drop(&mut self) {
        self.coordinator.finish_request();
    }
}

/// RAII permit decrementing active lease count on drop.
pub struct LeasePermit<'a> {
    coordinator: &'a ShutdownCoordinator,
}

impl Drop for LeasePermit<'_> {
    fn drop(&mut self) {
        self.coordinator.release_lease();
    }
}

/// Graceful shutdown & drain coordinator:
/// - 30s default drain budget (`drain_budget_secs`)
/// - `external_effects_enabled` strictly `false` in DEV-23
/// - Immediately stops new admission, lease acquisition, and external calls on drain
/// - Preserves recorded `UNKNOWN` effect IDs across shutdown (never retries or erases)
pub struct ShutdownCoordinator {
    pub drain_budget_secs: u64,
    pub external_effects_enabled: bool,
    draining: AtomicBool,
    in_flight_requests: AtomicUsize,
    active_leases: AtomicUsize,
    external_calls_started: AtomicUsize,
    unknown_effects: Mutex<BTreeSet<String>>,
    drain_started_at: Mutex<Option<Instant>>,
}

impl ShutdownCoordinator {
    pub fn new() -> Self {
        Self::with_drain_budget(DEFAULT_DRAIN_BUDGET_SECS)
    }

    pub fn with_drain_budget(drain_budget_secs: u64) -> Self {
        Self {
            drain_budget_secs,
            external_effects_enabled: false,
            draining: AtomicBool::new(false),
            in_flight_requests: AtomicUsize::new(0),
            active_leases: AtomicUsize::new(0),
            external_calls_started: AtomicUsize::new(0),
            unknown_effects: Mutex::new(BTreeSet::new()),
            drain_started_at: Mutex::new(None),
        }
    }

    /// Transitions coordinator into draining mode immediately.
    pub fn begin_drain(&self) {
        self.draining.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.drain_started_at.lock() {
            if guard.is_none() {
                *guard = Some(Instant::now());
            }
        }
    }

    /// Checks whether either local drain or global POSIX shutdown signal is active.
    pub fn is_draining(&self) -> bool {
        self.draining.load(Ordering::SeqCst) || shutdown_signal_received()
    }

    /// Synchronizes local drain state from the POSIX signal flag and returns
    /// whether shutdown/draining is active.
    pub fn sync_from_signal(&self) -> bool {
        if shutdown_signal_received() {
            self.begin_drain();
            true
        } else {
            self.draining.load(Ordering::SeqCst)
        }
    }

    /// Attempts to admit one new request. Fails closed (`false`) once draining.
    pub fn try_admit_request(&self) -> bool {
        if self.is_draining() {
            return false;
        }
        self.in_flight_requests.fetch_add(1, Ordering::SeqCst);
        if self.is_draining() {
            self.in_flight_requests.fetch_sub(1, Ordering::SeqCst);
            return false;
        }
        true
    }

    /// Marks one previously admitted request as finished.
    pub fn finish_request(&self) {
        let _ = self
            .in_flight_requests
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
                Some(v.saturating_sub(1))
            });
    }

    /// Admits a request with automatic RAII completion on drop.
    pub fn try_admit_request_guard(&self) -> Option<RequestPermit<'_>> {
        if self.try_admit_request() {
            Some(RequestPermit { coordinator: self })
        } else {
            None
        }
    }

    /// Attempts to acquire one worker lease. Fails closed (`false`) once draining.
    pub fn try_acquire_lease(&self) -> bool {
        if self.is_draining() {
            return false;
        }
        self.active_leases.fetch_add(1, Ordering::SeqCst);
        if self.is_draining() {
            self.active_leases.fetch_sub(1, Ordering::SeqCst);
            return false;
        }
        true
    }

    /// Releases one previously acquired worker lease.
    pub fn release_lease(&self) {
        let _ = self
            .active_leases
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
                Some(v.saturating_sub(1))
            });
    }

    /// Acquires a lease with automatic RAII release on drop.
    pub fn try_acquire_lease_guard(&self) -> Option<LeasePermit<'_>> {
        if self.try_acquire_lease() {
            Some(LeasePermit { coordinator: self })
        } else {
            None
        }
    }

    /// Attempts to start an external call. Always returns `false` when
    /// `external_effects_enabled == false` (DEV-23 invariant) or while draining.
    pub fn try_start_external_call(&self) -> bool {
        if !self.external_effects_enabled || self.is_draining() {
            return false;
        }
        self.external_calls_started.fetch_add(1, Ordering::SeqCst);
        true
    }

    /// Persists an `UNKNOWN` external effect identifier in memory so drain never
    /// drops or automatically retries it.
    pub fn record_unknown_effect(&self, effect_id: impl Into<String>) {
        let id = effect_id.into();
        if id.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.unknown_effects.lock() {
            guard.insert(id);
        }
    }

    /// Returns a deterministic sorted snapshot of preserved `UNKNOWN` effect IDs.
    pub fn unknown_effects(&self) -> Vec<String> {
        match self.unknown_effects.lock() {
            Ok(guard) => guard.iter().cloned().collect(),
            Err(poisoned) => poisoned.into_inner().iter().cloned().collect(),
        }
    }

    pub fn in_flight_count(&self) -> usize {
        self.in_flight_requests.load(Ordering::SeqCst)
    }

    pub fn active_lease_count(&self) -> usize {
        self.active_leases.load(Ordering::SeqCst)
    }

    pub fn external_calls_started(&self) -> usize {
        self.external_calls_started.load(Ordering::SeqCst)
    }

    /// Waits up to `min(timeout, drain_budget_secs)` for all in-flight requests
    /// and leases to finish. Returns `Ok(())` (`EXIT_OK`) when drained cleanly,
    /// or `Err(EXIT_TEMPFAIL)` (`75`) if work remains past the drain budget.
    /// Never erases recorded `UNKNOWN` effects.
    pub fn drain_complete(&self, timeout: Duration) -> Result<(), i32> {
        self.begin_drain();
        let budget = Duration::from_secs(self.drain_budget_secs);
        let effective_timeout = timeout.min(budget);
        let started = Instant::now();

        loop {
            if self.in_flight_count() == 0 && self.active_lease_count() == 0 {
                return Ok(());
            }
            let elapsed = started.elapsed();
            if elapsed >= effective_timeout {
                return Err(EXIT_TEMPFAIL);
            }
            let remaining = effective_timeout.saturating_sub(elapsed);
            thread::sleep(remaining.min(Duration::from_millis(5)));
        }
    }

    /// Runs `drain_complete` and maps the outcome directly to a POSIX exit code.
    pub fn exit_code_after_drain(&self, timeout: Duration) -> i32 {
        match self.drain_complete(timeout) {
            Ok(()) => EXIT_OK,
            Err(code) => code,
        }
    }
}

impl Default for ShutdownCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy_genesis_inputs() -> ReadinessInputs {
        ReadinessInputs {
            config_valid: true,
            cli_mode_matches_config: true,
            release_verified: true,
            secrets_resolved: true,
            db_connected: true,
            schema_compatible: true,
            db_clock_skew_secs: 0,
            draining: false,
            recovery: RecoverySnapshot::genesis(),
            external_effects_enabled: false,
        }
    }

    fn healthy_post_cold_inputs() -> ReadinessInputs {
        ReadinessInputs {
            recovery: RecoverySnapshot {
                state: RecoveryMode::Normal,
                generation: 2,
                fence: 1,
                case_id: Some("cold-case-001".to_owned()),
                lease_id: Some("cold-lease-001".to_owned()),
                cold_restore_ever_started: true,
                all_mandatory_targets_verified: true,
                completed_case_stored: true,
                final_receipt_fence_matches: true,
                valid_recovery_ready_ack_generation: Some(2),
                privacy_and_unknown_barriers_clear: true,
            },
            ..healthy_genesis_inputs()
        }
    }

    #[test]
    fn exit_codes_match_sysexits_contract() {
        assert_eq!(EXIT_OK, 0);
        assert_eq!(EXIT_USAGE, 64);
        assert_eq!(EXIT_UNAVAILABLE, 69);
        assert_eq!(EXIT_SOFTWARE, 70);
        assert_eq!(EXIT_TEMPFAIL, 75);
        assert_eq!(EXIT_CONFIG, 78);
    }

    #[test]
    fn genesis_opens_all_surfaces_without_recovery_ready_ack() {
        let inputs = healthy_genesis_inputs();
        assert!(inputs.recovery.is_genesis());
        assert!(inputs.recovery.valid_recovery_ready_ack_generation.is_none());

        for verdict in evaluate_all_surfaces(&inputs) {
            assert!(verdict.ready, "expected READY on {:?}", verdict.surface);
            assert_eq!(verdict.status, "READY");
            assert!(!verdict.post_cold);
            assert!(!verdict.external_effects_enabled);
            assert!(verdict.codes.is_empty());
        }
    }

    #[test]
    fn draining_and_prerequisite_failures_close_all_surfaces() {
        let mut draining_inputs = healthy_genesis_inputs();
        draining_inputs.draining = true;
        for verdict in evaluate_all_surfaces(&draining_inputs) {
            assert!(!verdict.ready);
            assert_eq!(verdict.status, "NOT_READY");
            assert_eq!(verdict.codes, vec!["SHUTTING_DOWN_DRAIN".to_owned()]);
        }

        // Clock skew boundaries: +/-2s allowed, +/-3s and i64::MIN denied.
        for ok_skew in [-2_i64, 0, 2] {
            let mut inputs = healthy_genesis_inputs();
            inputs.db_clock_skew_secs = ok_skew;
            assert!(evaluate_readiness(&inputs, AdmissionSurface::ProductIngress).ready);
        }
        for bad_skew in [-3_i64, 3, i64::MIN] {
            let mut inputs = healthy_genesis_inputs();
            inputs.db_clock_skew_secs = bad_skew;
            let verdict = evaluate_readiness(&inputs, AdmissionSurface::ProductIngress);
            assert!(!verdict.ready);
            assert!(verdict.codes.contains(&"CLOCK_UNSAFE".to_owned()));
        }

        let bad_all = ReadinessInputs {
            config_valid: false,
            cli_mode_matches_config: false,
            release_verified: false,
            secrets_resolved: false,
            db_connected: false,
            schema_compatible: false,
            db_clock_skew_secs: 5,
            draining: false,
            recovery: RecoverySnapshot::genesis(),
            external_effects_enabled: false,
        };
        let verdict = evaluate_readiness(&bad_all, AdmissionSurface::ProductStartup);
        assert!(!verdict.ready);
        for expected in [
            "CONFIG_INVALID",
            "PROCESS_MODE_MISMATCH",
            "RELEASE_INVALID",
            "SECRET_UNAVAILABLE",
            "STORAGE_UNAVAILABLE",
            "SCHEMA_INCOMPATIBLE",
            "CLOCK_UNSAFE",
        ] {
            assert!(
                verdict.codes.iter().any(|c| c == expected),
                "missing expected code {expected}"
            );
        }
    }

    #[test]
    fn post_cold_enforces_barrier_ack_and_rejects_contradictory_genesis() {
        // Full valid postcold opens all 5 surfaces.
        let valid = healthy_post_cold_inputs();
        for verdict in evaluate_all_surfaces(&valid) {
            assert!(verdict.ready, "expected postcold READY on {:?}", verdict.surface);
            assert!(verdict.post_cold);
        }

        // RestoreLocked and ReopenPending close all surfaces even with valid ACK.
        for locked_state in [RecoveryMode::RestoreLocked, RecoveryMode::ReopenPending] {
            let mut inputs = healthy_post_cold_inputs();
            inputs.recovery.state = locked_state;
            for verdict in evaluate_all_surfaces(&inputs) {
                assert!(!verdict.ready);
                assert!(verdict.post_cold);
                assert_eq!(verdict.codes, vec!["RESTORE_BARRIER_CLOSED".to_owned()]);
            }
        }

        // Missing or stale RecoveryReadyAck denies all surfaces.
        let mut missing_ack = healthy_post_cold_inputs();
        missing_ack.recovery.valid_recovery_ready_ack_generation = None;
        for verdict in evaluate_all_surfaces(&missing_ack) {
            assert!(!verdict.ready);
            assert!(verdict.codes.contains(&"RECOVERY_READY_ACK_REQUIRED".to_owned()));
        }

        let mut stale_ack = healthy_post_cold_inputs();
        stale_ack.recovery.valid_recovery_ready_ack_generation = Some(1);
        for verdict in evaluate_all_surfaces(&stale_ack) {
            assert!(!verdict.ready);
            assert!(verdict.codes.contains(&"RECOVERY_READY_ACK_REQUIRED".to_owned()));
        }

        // Contradictory fence == 0 with cold_restore_ever_started or case/lease is NEVER genesis.
        let mut contradictory = healthy_genesis_inputs();
        contradictory.recovery.cold_restore_ever_started = true;
        let verdict = evaluate_readiness(&contradictory, AdmissionSurface::OpEntry);
        assert!(!verdict.ready);
        assert!(verdict.post_cold);
        assert!(verdict.codes.contains(&"RECOVERY_FENCE_INVALID".to_owned()));

        // Missing targets/case/receipt/privacy barriers each fail closed.
        let mut missing_targets = healthy_post_cold_inputs();
        missing_targets.recovery.all_mandatory_targets_verified = false;
        assert!(!evaluate_readiness(&missing_targets, AdmissionSurface::WorkerAdmission).ready);

        let mut missing_case = healthy_post_cold_inputs();
        missing_case.recovery.completed_case_stored = false;
        assert!(!evaluate_readiness(&missing_case, AdmissionSurface::BootstrapAdmission).ready);

        let mut bad_receipt = healthy_post_cold_inputs();
        bad_receipt.recovery.final_receipt_fence_matches = false;
        assert!(!evaluate_readiness(&bad_receipt, AdmissionSurface::ProductIngress).ready);

        let mut dirty_barriers = healthy_post_cold_inputs();
        dirty_barriers.recovery.privacy_and_unknown_barriers_clear = false;
        assert!(!evaluate_readiness(&dirty_barriers, AdmissionSurface::ProductStartup).ready);
    }

    #[test]
    fn shutdown_coordinator_drains_cleanly_blocks_new_work_and_preserves_unknown() {
        let coord = ShutdownCoordinator::new();
        assert_eq!(coord.drain_budget_secs, DEFAULT_DRAIN_BUDGET_SECS);
        assert!(!coord.external_effects_enabled);
        assert!(!coord.try_start_external_call());
        assert_eq!(coord.external_calls_started(), 0);

        assert!(coord.try_admit_request());
        assert!(coord.try_acquire_lease());
        coord.record_unknown_effect("eff-unknown-001");
        coord.record_unknown_effect("eff-unknown-002");
        assert_eq!(coord.in_flight_count(), 1);
        assert_eq!(coord.active_lease_count(), 1);

        coord.begin_drain();
        assert!(coord.is_draining());
        assert!(!coord.try_admit_request());
        assert!(!coord.try_acquire_lease());
        assert!(!coord.try_start_external_call());

        // Timeout while work still in flight yields EXIT_TEMPFAIL (75).
        assert_eq!(
            coord.drain_complete(Duration::from_millis(10)),
            Err(EXIT_TEMPFAIL)
        );

        // Once in-flight work finishes, drain completes cleanly with EXIT_OK (0).
        coord.finish_request();
        coord.release_lease();
        assert_eq!(coord.exit_code_after_drain(Duration::from_millis(50)), EXIT_OK);
        assert_eq!(coord.external_calls_started(), 0);

        // UNKNOWN effects remain preserved across shutdown.
        assert_eq!(
            coord.unknown_effects(),
            vec!["eff-unknown-001".to_owned(), "eff-unknown-002".to_owned()]
        );
    }

    #[test]
    fn all_five_surfaces_enforce_unified_fail_closed_invariants() {
        let assert_all_five_denied = |inputs: &ReadinessInputs, expected_code: &str| {
            let verdicts = evaluate_all_surfaces(inputs);
            assert_eq!(verdicts.len(), 5);
            let first_codes = &verdicts[0].codes;
            for verdict in &verdicts {
                assert!(
                    !verdict.ready,
                    "expected NOT_READY on {:?} for {expected_code}",
                    verdict.surface
                );
                assert_eq!(verdict.status, "NOT_READY");
                assert_eq!(
                    &verdict.codes, first_codes,
                    "surface {:?} diverged from unified predicate",
                    verdict.surface
                );
                assert!(
                    verdict.codes.iter().any(|c| c == expected_code),
                    "expected code {expected_code} on {:?}, got {:?}",
                    verdict.surface,
                    verdict.codes
                );
            }
        };

        // Unverified fail-closed recovery snapshot & fail-closed inputs deny all 5 surfaces.
        let mut unverified = healthy_genesis_inputs();
        unverified.recovery = RecoverySnapshot::unverified_fail_closed();
        assert!(unverified.recovery.is_unverified_fail_closed());
        assert!(unverified.recovery.is_post_cold());
        assert_all_five_denied(&unverified, "RESTORE_BARRIER_CLOSED");
        assert_all_five_denied(&unverified, "RECOVERY_CONTROL_UNVERIFIED");

        let fc_inputs = ReadinessInputs::fail_closed();
        assert_all_five_denied(&fc_inputs, "RECOVERY_CONTROL_UNVERIFIED");
        assert_all_five_denied(&fc_inputs, "CONFIG_INVALID");
        assert_all_five_denied(&fc_inputs, "STORAGE_UNAVAILABLE");

        // Every single prerequisite failure closes all 5 surfaces identically.
        let mut no_db = healthy_genesis_inputs();
        no_db.db_connected = false;
        assert_all_five_denied(&no_db, "STORAGE_UNAVAILABLE");

        let mut bad_schema = healthy_genesis_inputs();
        bad_schema.schema_compatible = false;
        assert_all_five_denied(&bad_schema, "SCHEMA_INCOMPATIBLE");

        let mut bad_cfg = healthy_genesis_inputs();
        bad_cfg.config_valid = false;
        assert_all_five_denied(&bad_cfg, "CONFIG_INVALID");

        let mut bad_rel = healthy_genesis_inputs();
        bad_rel.release_verified = false;
        assert_all_five_denied(&bad_rel, "RELEASE_INVALID");

        let mut bad_sec = healthy_genesis_inputs();
        bad_sec.secrets_resolved = false;
        assert_all_five_denied(&bad_sec, "SECRET_UNAVAILABLE");

        let mut bad_skew = healthy_genesis_inputs();
        bad_skew.db_clock_skew_secs = 3;
        assert_all_five_denied(&bad_skew, "CLOCK_UNSAFE");

        // Contradictory Genesis histories (generation > 0, stray ACK, stray case/lease)
        // never fall back to Genesis and deny all 5 surfaces.
        let mut stray_gen = healthy_genesis_inputs();
        stray_gen.recovery.generation = 2;
        assert!(!stray_gen.recovery.is_genesis());
        assert_all_five_denied(&stray_gen, "RECOVERY_HISTORY_CONTRADICTION");
        assert_all_five_denied(&stray_gen, "RECOVERY_FENCE_INVALID");

        let mut stray_ack = healthy_genesis_inputs();
        stray_ack.recovery.valid_recovery_ready_ack_generation = Some(1);
        assert!(!stray_ack.recovery.is_genesis());
        assert_all_five_denied(&stray_ack, "RECOVERY_FENCE_INVALID");

        let mut stray_lease = healthy_genesis_inputs();
        stray_lease.recovery.lease_id = Some("lease-orphan".to_owned());
        assert!(!stray_lease.recovery.is_genesis());
        assert_all_five_denied(&stray_lease, "RECOVERY_FENCE_INVALID");

        // PostCold Normal missing empty/none case_id or cold_restore_ever_started fails all 5.
        let mut empty_case = healthy_post_cold_inputs();
        empty_case.recovery.case_id = Some(String::new());
        assert_all_five_denied(&empty_case, "RECOVERY_CASE_INCOMPLETE");

        let mut wiped_flag = healthy_post_cold_inputs();
        wiped_flag.recovery.cold_restore_ever_started = false;
        assert_all_five_denied(&wiped_flag, "RECOVERY_HISTORY_CONTRADICTION");
    }

    #[test]
    fn process_mode_cli_and_capabilities() {
        assert_eq!(ProcessMode::parse_cli("ingress"), Some(ProcessMode::Ingress));
        assert_eq!(ProcessMode::parse_cli("worker"), Some(ProcessMode::Worker));
        assert_eq!(ProcessMode::parse_cli("all"), Some(ProcessMode::All));
        assert_eq!(ProcessMode::parse_cli("unknown"), None);

        assert!(ProcessMode::Ingress.allows_ingress());
        assert!(!ProcessMode::Ingress.allows_worker());
        assert!(!ProcessMode::Worker.allows_ingress());
        assert!(ProcessMode::Worker.allows_worker());
        assert!(ProcessMode::All.allows_ingress());
        assert!(ProcessMode::All.allows_worker());
    }
}
