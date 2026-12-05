//! Scoped OP_CASE diagnostics projection, HMAC cursor pagination, wire-size
//! bounding, mandatory read audit, and defense-in-depth redaction verification.
#![allow(dead_code)]

use super::{
    model::{
        MAX_DIAGNOSTIC_ROWS, MAX_DIAGNOSTIC_WIRE_BYTES, MAX_OP_ID_LEN, OP_CURSOR_TTL_SECS,
        OpCommand,
    },
    policy::{self, AuthorizedDiagnosticScope},
    redact::{
        self, DiagnosticResult, DiagnosticSeverity, OpDiagnosticRow, RawDiagnosticCandidate,
    },
    session::OpServerContext,
    store,
};
use crate::{
    effect_outbox::model::{AttemptResult, AttemptStatus, OperationStatus},
    mfa::{
        MfaState,
        shared::{MfaError, MfaResult},
    },
    rule_automation::model::{AutomationWindowKind, CommitStatus, EvaluationState},
    support_tickets::model::ExternalMeasureState,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const OP_CURSOR_HMAC_DOMAIN: &str = "OP_CASE_CURSOR_V1";
const MAX_CURSOR_LEN: usize = 2048;
const AUDIT_ID_PLACEHOLDER: &str = "dev21.audit.00000000000000000000000000000000";

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct DiagnosticsPage {
    pub(crate) case_id: String,
    pub(crate) grant_id: String,
    pub(crate) ticket_id: String,
    pub(crate) rows: Vec<OpDiagnosticRow>,
    pub(crate) next_cursor: Option<String>,
    pub(crate) read_audit_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CursorPayload {
    principal_id: String,
    session_id: String,
    case_id: String,
    case_version: u64,
    grant_id: String,
    grant_version: u64,
    ticket_id: String,
    resource_id: Option<String>,
    last_occurred_at: i64,
    last_id: String,
    expires_at: i64,
}

fn require_mac_key(mac_key: &[u8]) -> MfaResult<()> {
    if mac_key.is_empty() {
        return Err(MfaError::AuthorityUnavailable);
    }
    Ok(())
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn bounded_diag_id(prefix: &str, raw_id: &str) -> String {
    let safe_raw = !raw_id.is_empty()
        && raw_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'));
    if safe_raw && prefix.len() + raw_id.len() <= MAX_OP_ID_LEN {
        format!("{prefix}{raw_id}")
    } else {
        let digest = Sha256::digest(raw_id.as_bytes());
        format!("{prefix}{}", encode_hex_lower(&digest[..16]))
    }
}

fn sign_cursor(
    mac_key: &[u8],
    ctx: &OpServerContext,
    auth_scope: &AuthorizedDiagnosticScope,
    resource_id: Option<&str>,
    last_row: &OpDiagnosticRow,
    now: i64,
) -> MfaResult<String> {
    let expires_at = now
        .checked_add(OP_CURSOR_TTL_SECS)
        .ok_or(MfaError::InvalidInput)?
        .min(auth_scope.authority_expires_at);
    if now >= expires_at {
        return Err(MfaError::Expired);
    }
    let payload = CursorPayload {
        principal_id: ctx.principal_id().to_owned(),
        session_id: ctx.session_id().to_owned(),
        case_id: auth_scope.case_id.clone(),
        case_version: auth_scope.case_version,
        grant_id: auth_scope.grant_id.clone(),
        grant_version: auth_scope.grant_version,
        ticket_id: auth_scope.ticket_id.clone(),
        resource_id: resource_id.map(str::to_owned),
        last_occurred_at: last_row.occurred_at,
        last_id: last_row.diagnostic_id.clone(),
        expires_at,
    };
    encode_cursor_payload(mac_key, &payload)
}

fn encode_cursor_payload(mac_key: &[u8], payload: &CursorPayload) -> MfaResult<String> {
    let payload_bytes = serde_json::to_vec(payload).map_err(|_| MfaError::InvalidInput)?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(&payload_bytes);
    let mac_hex = store::hmac_hex(mac_key, OP_CURSOR_HMAC_DOMAIN, &payload_bytes)?;
    Ok(format!("{payload_b64}.{mac_hex}"))
}

fn decode_and_verify_cursor_raw(mac_key: &[u8], tok: &str) -> MfaResult<CursorPayload> {
    if tok.is_empty() || tok.len() > MAX_CURSOR_LEN {
        return Err(MfaError::InvalidInput);
    }
    let (payload_b64, mac_hex) = tok.split_once('.').ok_or(MfaError::InvalidInput)?;
    if payload_b64.is_empty() || mac_hex.is_empty() || mac_hex.contains('.') {
        return Err(MfaError::InvalidInput);
    }
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| MfaError::InvalidInput)?;
    if URL_SAFE_NO_PAD.encode(&payload_bytes) != payload_b64 {
        return Err(MfaError::InvalidInput);
    }
    let expected_mac = store::hmac_hex(mac_key, OP_CURSOR_HMAC_DOMAIN, &payload_bytes)?;
    if !store::constant_time_eq_hex(mac_hex, &expected_mac) {
        return Err(MfaError::Denied);
    }
    let payload: CursorPayload =
        serde_json::from_slice(&payload_bytes).map_err(|_| MfaError::InvalidInput)?;
    store::validate_id(&payload.last_id)?;
    Ok(payload)
}

fn verify_cursor(
    mac_key: &[u8],
    ctx: &OpServerContext,
    auth_scope: &AuthorizedDiagnosticScope,
    resource_id: Option<&str>,
    tok: &str,
    now: i64,
) -> MfaResult<(i64, String)> {
    let payload = decode_and_verify_cursor_raw(mac_key, tok)?;
    if payload.principal_id != ctx.principal_id()
        || payload.session_id != ctx.session_id()
        || payload.case_id != auth_scope.case_id
        || payload.case_version != auth_scope.case_version
        || payload.grant_id != auth_scope.grant_id
        || payload.grant_version != auth_scope.grant_version
        || payload.ticket_id != auth_scope.ticket_id
        || payload.resource_id.as_deref() != resource_id
    {
        return Err(MfaError::Denied);
    }
    if payload.expires_at > auth_scope.authority_expires_at {
        return Err(MfaError::Denied);
    }
    if now >= payload.expires_at {
        return Err(MfaError::Expired);
    }
    Ok((payload.last_occurred_at, payload.last_id))
}

fn collect_scoped_candidates(
    state: &MfaState,
    auth_scope: &AuthorizedDiagnosticScope,
    effective_resources: &BTreeSet<&str>,
) -> Vec<RawDiagnosticCandidate> {
    let mut candidates = Vec::new();
    let tenant_id = auth_scope.tenant_id.as_str();
    let ticket_id = auth_scope.ticket_id.as_str();

    // 1. Support ticket metadata, appeal basis external state, and lifecycle events
    // for the exact authorized linked ticket ONLY. Never read message bodies,
    // resolution participant_reason, author_id, assignee_id, or actor_id.
    if let Some(ticket) = state.support.tickets.get(ticket_id) {
        if ticket.tenant_id == tenant_id {
            let ticket_res = ticket.topic_resource_id.as_deref();
            let ticket_res_allowed = ticket_res.is_none_or(|r| effective_resources.contains(r));

            if ticket_res_allowed {
                candidates.push(RawDiagnosticCandidate {
                    id: bounded_diag_id("sup.open.", &ticket.id),
                    occurred_at: ticket.created_at,
                    component: "SUPPORT".to_owned(),
                    code: "SUPPORT_TICKET_OPEN".to_owned(),
                    severity: DiagnosticSeverity::Info,
                    result: DiagnosticResult::Ok,
                    resource_id: ticket_res.map(str::to_owned),
                    operation_state: Some(format!("{:?}", ticket.state)),
                    attempt_state: None,
                    error_class: None,
                });
            }

            if let Some(basis) = ticket.basis.as_ref() {
                if basis.tenant_id == tenant_id {
                    let basis_res = basis.resource_id.as_deref().or(ticket_res);
                    if basis_res.is_none_or(|r| effective_resources.contains(r)) {
                        let (severity, result) = match basis.external_state {
                            ExternalMeasureState::Unknown => {
                                (DiagnosticSeverity::Warn, DiagnosticResult::Unknown)
                            }
                            ExternalMeasureState::ObservedActive
                            | ExternalMeasureState::ObservedAbsent => {
                                (DiagnosticSeverity::Info, DiagnosticResult::Ok)
                            }
                        };
                        candidates.push(RawDiagnosticCandidate {
                            id: bounded_diag_id(
                                "sup.basis.",
                                &format!("{}.{}", ticket.id, basis.restriction_id),
                            ),
                            occurred_at: basis.observed_at,
                            component: "SUPPORT".to_owned(),
                            code: "SUPPORT_APPEAL_BASIS".to_owned(),
                            severity,
                            result,
                            resource_id: basis_res.map(str::to_owned),
                            operation_state: None,
                            attempt_state: Some(format!("{:?}", basis.external_state)),
                            error_class: None,
                        });
                    }
                }
            }

            if ticket_res_allowed {
                for ev in state.support.events.values() {
                    if ev.ticket_id == ticket_id && ev.tenant_id == tenant_id {
                        candidates.push(RawDiagnosticCandidate {
                            id: bounded_diag_id("sup.ev.", &ev.id),
                            occurred_at: ev.occurred_at,
                            component: "SUPPORT".to_owned(),
                            code: "SUPPORT_TICKET_LIFECYCLE".to_owned(),
                            severity: DiagnosticSeverity::Info,
                            result: DiagnosticResult::Ok,
                            resource_id: ticket_res.map(str::to_owned),
                            operation_state: Some(format!("{:?}", ev.kind)),
                            attempt_state: None,
                            error_class: None,
                        });
                    }
                }
            }
        }
    }

    // 2. Scoped effect outbox operation/attempt states matching (tenant_id, effective_resources).
    for effect in state.effect_outbox.effects.values() {
        if effect.authority.coordinates.project_id != tenant_id
            || !effective_resources.contains(effect.authority.coordinates.resource_id.as_str())
        {
            continue;
        }
        let op = state.effect_outbox.operations.get(&effect.operation_id);
        let latest_attempt = effect
            .attempt_ids
            .last()
            .and_then(|aid| state.effect_outbox.attempts.get(aid));

        let (severity, result) = match op.map(|o| o.status) {
            Some(OperationStatus::Confirmed | OperationStatus::Queued | OperationStatus::Running) => {
                (DiagnosticSeverity::Info, DiagnosticResult::Ok)
            }
            Some(OperationStatus::Unknown) => {
                (DiagnosticSeverity::Warn, DiagnosticResult::Unknown)
            }
            Some(
                OperationStatus::Cancelled | OperationStatus::Superseded | OperationStatus::Expired,
            ) => (DiagnosticSeverity::Warn, DiagnosticResult::Denied),
            Some(OperationStatus::Failed) => {
                (DiagnosticSeverity::Error, DiagnosticResult::Failed)
            }
            None => match latest_attempt.map(|a| a.status) {
                Some(
                    AttemptStatus::AckSuccess
                    | AttemptStatus::Prepared
                    | AttemptStatus::SendStarted,
                ) => (DiagnosticSeverity::Info, DiagnosticResult::Ok),
                Some(AttemptStatus::DefinitiveRefusal) => {
                    (DiagnosticSeverity::Error, DiagnosticResult::Failed)
                }
                Some(AttemptStatus::Ambiguous) | None => {
                    (DiagnosticSeverity::Warn, DiagnosticResult::Unknown)
                }
            },
        };

        let error_class = latest_attempt.and_then(|a| a.result).and_then(|r| match r {
            AttemptResult::SyntheticConfirmed => None,
            AttemptResult::TemporaryNonApplication
            | AttemptResult::PermanentNonApplication
            | AttemptResult::PossibleApplication => Some(format!("{r:?}")),
        });

        candidates.push(RawDiagnosticCandidate {
            id: bounded_diag_id("outbox.op.", &effect.operation_id),
            occurred_at: op.map_or(effect.next_attempt_at, |o| o.updated_at),
            component: "OUTBOX".to_owned(),
            code: "OUTBOX_OPERATION_STATE".to_owned(),
            severity,
            result,
            resource_id: Some(effect.authority.coordinates.resource_id.clone()),
            operation_state: op.map(|o| format!("{:?}", o.status)),
            attempt_state: latest_attempt.map(|a| format!("{:?}", a.status)),
            error_class,
        });
    }

    // 3. Scoped event inbox observed metadata matching (tenant_id, effective_resources).
    for rec in state.event_inbox.records.values() {
        if rec.coordinates.project_id != tenant_id
            || !effective_resources.contains(rec.coordinates.resource_id.as_str())
        {
            continue;
        }
        candidates.push(RawDiagnosticCandidate {
            id: bounded_diag_id("inbox.ev.", &rec.event_id),
            occurred_at: rec.received_at,
            component: "INBOX".to_owned(),
            code: "INBOX_EVENT_OBSERVED".to_owned(),
            severity: if rec.quarantined {
                DiagnosticSeverity::Warn
            } else {
                DiagnosticSeverity::Info
            },
            result: if rec.quarantined {
                DiagnosticResult::Denied
            } else {
                DiagnosticResult::Ok
            },
            resource_id: Some(rec.coordinates.resource_id.clone()),
            operation_state: Some(
                if rec.quarantined {
                    "QUARANTINED"
                } else {
                    "RECEIVED"
                }
                .to_owned(),
            ),
            attempt_state: None,
            error_class: if rec.quarantined {
                Some("CONFLICTING_REPLAY".to_owned())
            } else {
                None
            },
        });
    }

    // 4. Scoped saved rule metadata matching (tenant_id, effective_resources).
    for (record_key, saved) in &state.rules.records {
        if saved.spec.tenant_id != tenant_id
            || !effective_resources.contains(saved.spec.resource_id.as_str())
        {
            continue;
        }
        candidates.push(RawDiagnosticCandidate {
            id: bounded_diag_id("rules.saved.", record_key),
            occurred_at: saved.saved_at,
            component: "RULES".to_owned(),
            code: "RULES_EVALUATION_RESULT".to_owned(),
            severity: DiagnosticSeverity::Info,
            result: DiagnosticResult::Ok,
            resource_id: Some(saved.spec.resource_id.clone()),
            operation_state: Some(
                if saved.spec.enabled {
                    "RULE_ENABLED"
                } else {
                    "RULE_DISABLED"
                }
                .to_owned(),
            ),
            attempt_state: None,
            error_class: None,
        });
    }

    // 5. Scoped causal rule evaluation & automation budget metadata matching
    // (tenant_id, effective_resources).
    for eval in state.causal.evaluations.values() {
        if eval.key.tenant_id != tenant_id
            || !effective_resources.contains(eval.input.coordinates.resource_id.as_str())
        {
            continue;
        }
        let commit = eval
            .commit_id
            .as_deref()
            .and_then(|cid| state.causal.commits.get(cid));
        let (severity, result) = match commit.map(|c| c.status) {
            Some(CommitStatus::Match | CommitStatus::NoMatch) => {
                (DiagnosticSeverity::Info, DiagnosticResult::Ok)
            }
            Some(CommitStatus::Stopped) => {
                (DiagnosticSeverity::Warn, DiagnosticResult::Denied)
            }
            None => match eval.state {
                EvaluationState::Stopped => (DiagnosticSeverity::Warn, DiagnosticResult::Denied),
                EvaluationState::Ready
                | EvaluationState::Evaluating
                | EvaluationState::Planned => (DiagnosticSeverity::Info, DiagnosticResult::Ok),
            },
        };
        candidates.push(RawDiagnosticCandidate {
            id: bounded_diag_id("rules.eval.", &eval.id),
            occurred_at: commit.map_or(eval.created_at, |c| c.committed_at),
            component: "RULES".to_owned(),
            code: "RULES_EVALUATION_RESULT".to_owned(),
            severity,
            result,
            resource_id: Some(eval.input.coordinates.resource_id.clone()),
            operation_state: Some(format!("{:?}", eval.state)),
            attempt_state: commit.map(|c| format!("{:?}", c.status)),
            error_class: commit.and_then(|c| c.reason).map(|r| format!("{r:?}")),
        });
    }

    for root in state.causal.roots.values() {
        if root.key.tenant_id != tenant_id
            || !effective_resources.contains(root.source.coordinates.resource_id.as_str())
        {
            continue;
        }
        candidates.push(RawDiagnosticCandidate {
            id: bounded_diag_id("auto.root.", &root.id),
            occurred_at: root.closed_at.unwrap_or(root.created_at),
            component: "AUTOMATION".to_owned(),
            code: "AUTOMATION_BUDGET_STATE".to_owned(),
            severity: DiagnosticSeverity::Info,
            result: DiagnosticResult::Ok,
            resource_id: Some(root.source.coordinates.resource_id.clone()),
            operation_state: Some(format!("{:?}", root.state)),
            attempt_state: None,
            error_class: None,
        });
    }

    for win in state.causal.windows.values() {
        if win.key.kind != AutomationWindowKind::Resource
            || win.key.tenant_id != tenant_id
            || !effective_resources.contains(win.key.scope_id.as_str())
        {
            continue;
        }
        candidates.push(RawDiagnosticCandidate {
            id: bounded_diag_id("auto.win.", &win.id),
            occurred_at: win.key.minute_start,
            component: "AUTOMATION".to_owned(),
            code: "AUTOMATION_BUDGET_STATE".to_owned(),
            severity: DiagnosticSeverity::Info,
            result: DiagnosticResult::Ok,
            resource_id: Some(win.key.scope_id.clone()),
            operation_state: Some("RESOURCE_WINDOW_ACTIVE".to_owned()),
            attempt_state: None,
            error_class: None,
        });
    }

    candidates
}

fn is_safe_wire_keyword(val: &str) -> bool {
    const SAFE_KEYWORDS: &[&str] = &[
        "open",
        "closed",
        "assigned",
        "inreview",
        "resolved",
        "info",
        "warn",
        "error",
        "denied",
        "failed",
        "unknown",
        "support",
        "inbox",
        "outbox",
        "rules",
        "automation",
        "authority",
        "other",
        "rows",
        "code",
        "result",
        "severity",
        "component",
        "queued",
        "running",
        "confirmed",
        "expired",
        "cancelled",
        "created",
        "replied",
        "received",
        "ready",
        "stopped",
        "match",
        "nomatch",
        "planned",
    ];
    SAFE_KEYWORDS.iter().any(|kw| val.eq_ignore_ascii_case(kw))
}

fn collect_forbidden_values<'a>(
    state: &'a MfaState,
    auth_scope: &AuthorizedDiagnosticScope,
) -> Vec<&'a str> {
    let mut set: BTreeSet<&'a str> = BTreeSet::new();
    let mut push = |val: &'a str| {
        if val.len() < 4 {
            return;
        }
        if val.len() <= 10 && val.bytes().all(|b| b.is_ascii_digit()) {
            return;
        }
        if is_safe_wire_keyword(val)
            || auth_scope.case_id.contains(val)
            || auth_scope.grant_id.contains(val)
            || auth_scope.ticket_id.contains(val)
            || auth_scope
                .allowed_resource_ids
                .iter()
                .any(|r| r.contains(val))
        {
            return;
        }
        set.insert(val);
    };

    for msg in state.support.messages.values() {
        push(msg.body.as_str());
        push(msg.author_id.as_str());
    }

    for ticket in state.support.tickets.values() {
        push(ticket.author_id.as_str());
        if let Some(assignee) = ticket.assignee_id.as_deref() {
            push(assignee);
        }
        if let Some(basis) = ticket.basis.as_ref() {
            push(basis.subject_id.as_str());
        }
        if let Some(review) = ticket.review.as_ref() {
            push(review.reviewer_id.as_str());
        }
        if let Some(res) = ticket.resolution.as_ref() {
            push(res.resolver_id.as_str());
            push(res.participant_reason.as_str());
        }
        for entry in &ticket.history {
            push(entry.actor_id.as_str());
            if let Some(assignee) = entry.assignee_id.as_deref() {
                push(assignee);
            }
            if let Some(review) = entry.review.as_ref() {
                push(review.reviewer_id.as_str());
            }
            if let Some(res) = entry.resolution.as_ref() {
                push(res.resolver_id.as_str());
                push(res.participant_reason.as_str());
            }
        }
    }

    for ev in state.support.events.values() {
        push(ev.actor_id.as_str());
    }

    for principal in state.op_case.principals.values() {
        push(principal.id.as_str());
        push(principal.provider_subject.as_str());
    }

    for entry in state.op_case.roster.values() {
        push(entry.provider_subject.as_str());
        for fp in &entry.allowed_fingerprints {
            push(fp.as_str());
        }
    }

    for factor in state.op_case.factors.values() {
        push(factor.credential_fingerprint.as_str());
    }

    for session in state.op_case.sessions.values() {
        push(session.secret_hash.as_str());
    }

    for challenge in state.op_case.challenges.values() {
        push(challenge.nonce.as_str());
        push(challenge.init_secret_hash.as_str());
    }

    set.into_iter().collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn read_scoped_diagnostics(
    state: &mut MfaState,
    mac_key: &[u8],
    ctx: &OpServerContext,
    case_id: &str,
    grant_id: &str,
    ticket_id: &str,
    resource_id: Option<&str>,
    limit: usize,
    cursor: Option<&str>,
    now: i64,
) -> MfaResult<DiagnosticsPage> {
    if !(1..=MAX_DIAGNOSTIC_ROWS).contains(&limit) {
        return Err(MfaError::InvalidInput);
    }

    // Every page MUST be freshly reauthorized against current server state.
    let auth_scope = policy::authorize_scoped_diagnostics(
        state,
        ctx,
        case_id,
        grant_id,
        ticket_id,
        resource_id,
        now,
    )?;

    require_mac_key(mac_key)?;

    if auth_scope.allowed_resource_ids.is_empty() {
        return Err(MfaError::Denied);
    }
    if now >= auth_scope.authority_expires_at {
        return Err(MfaError::Expired);
    }
    if let Some(req_res) = resource_id {
        if !auth_scope.allowed_resource_ids.iter().any(|r| r == req_res) {
            return Err(MfaError::Denied);
        }
    }

    let after_cursor = match cursor {
        Some(tok) => Some(verify_cursor(
            mac_key,
            ctx,
            &auth_scope,
            resource_id,
            tok,
            now,
        )?),
        None => None,
    };

    let candidates = {
        let effective_resources: BTreeSet<&str> = match resource_id {
            Some(req_res) => BTreeSet::from([req_res]),
            None => auth_scope
                .allowed_resource_ids
                .iter()
                .map(String::as_str)
                .collect(),
        };
        collect_scoped_candidates(state, &auth_scope, &effective_resources)
    };

    let mut redacted_rows: Vec<OpDiagnosticRow> = candidates
        .into_iter()
        .filter_map(redact::redact_candidate)
        .collect();
    redacted_rows.sort_by(|a, b| {
        a.occurred_at
            .cmp(&b.occurred_at)
            .then_with(|| a.diagnostic_id.cmp(&b.diagnostic_id))
    });
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    redacted_rows.retain(|row| seen_ids.insert(row.diagnostic_id.clone()));

    let filtered_rows: Vec<OpDiagnosticRow> = match after_cursor {
        Some((last_at, last_id)) => redacted_rows
            .into_iter()
            .filter(|row| {
                (row.occurred_at, row.diagnostic_id.as_str()) > (last_at, last_id.as_str())
            })
            .collect(),
        None => redacted_rows,
    };

    let mut packed_rows: Vec<OpDiagnosticRow> = Vec::new();
    let mut next_cursor: Option<String> = None;

    for (idx, row) in filtered_rows.iter().take(limit).enumerate() {
        let has_more = idx + 1 < filtered_rows.len();
        let candidate_cursor = if has_more {
            Some(sign_cursor(
                mac_key,
                ctx,
                &auth_scope,
                resource_id,
                row,
                now,
            )?)
        } else {
            None
        };

        let mut probe_rows = packed_rows.clone();
        probe_rows.push(row.clone());
        let probe = DiagnosticsPage {
            case_id: auth_scope.case_id.clone(),
            grant_id: auth_scope.grant_id.clone(),
            ticket_id: auth_scope.ticket_id.clone(),
            rows: probe_rows,
            next_cursor: candidate_cursor.clone(),
            read_audit_id: AUDIT_ID_PLACEHOLDER.to_owned(),
        };
        let probe_len = serde_json::to_vec(&probe)
            .map_err(|_| MfaError::InvalidInput)?
            .len();
        if probe_len > MAX_DIAGNOSTIC_WIRE_BYTES {
            break;
        }
        packed_rows.push(row.clone());
        next_cursor = candidate_cursor;
    }

    if !filtered_rows.is_empty() && packed_rows.is_empty() {
        return Err(MfaError::InvalidInput);
    }

    let audit_len_before = state.op_case.audit.len();
    let read_audit_id = store::record_audit(
        &mut state.op_case,
        OpCommand::OpDiagnosticsRead,
        ctx.principal_id(),
        ctx.session_id(),
        Some(&auth_scope.case_id),
        Some(&auth_scope.grant_id),
        "ALLOWED",
        now,
    )?;

    let page = DiagnosticsPage {
        case_id: auth_scope.case_id.clone(),
        grant_id: auth_scope.grant_id.clone(),
        ticket_id: auth_scope.ticket_id.clone(),
        rows: packed_rows,
        next_cursor,
        read_audit_id,
    };

    let wire_json = match serde_json::to_vec(&page) {
        Ok(bytes) if bytes.len() <= MAX_DIAGNOSTIC_WIRE_BYTES => bytes,
        _ => {
            state.op_case.audit.truncate(audit_len_before);
            return Err(MfaError::InvalidInput);
        }
    };

    let safety_check = {
        let forbidden = collect_forbidden_values(state, &auth_scope);
        redact::assert_redacted_wire_safe(&wire_json, &forbidden)
    };
    if let Err(err) = safety_check {
        state.op_case.audit.truncate(audit_len_before);
        return Err(err);
    }

    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_diag_id_is_deterministic_and_bounded() {
        let short = bounded_diag_id("sup.open.", "dev20.ticket.01");
        assert_eq!(short, "sup.open.dev20.ticket.01");
        assert!(store::validate_id(&short).is_ok());

        let long_raw = "x".repeat(MAX_OP_ID_LEN + 32);
        let hashed_a = bounded_diag_id("rules.saved.", &long_raw);
        let hashed_b = bounded_diag_id("rules.saved.", &long_raw);
        assert_eq!(hashed_a, hashed_b);
        assert!(hashed_a.len() <= MAX_OP_ID_LEN);
        assert!(store::validate_id(&hashed_a).is_ok());

        let unsafe_raw = "bad key with spaces|and/chars";
        let sanitized = bounded_diag_id("rules.saved.", unsafe_raw);
        assert!(sanitized.starts_with("rules.saved."));
        assert!(store::validate_id(&sanitized).is_ok());
    }

    #[test]
    fn cursor_hmac_roundtrip_and_tamper_rejection() {
        let key = b"synthetic-dev21-cursor-mac-key-32b";
        let payload = CursorPayload {
            principal_id: "dev21.op_principal.01".into(),
            session_id: "dev21.op_sess.01".into(),
            case_id: "dev21.case.01".into(),
            case_version: 2,
            grant_id: "dev21.grant.01".into(),
            grant_version: 3,
            ticket_id: "dev20.ticket.01".into(),
            resource_id: Some("res.01".into()),
            last_occurred_at: 1_700_000_100,
            last_id: "sup.open.dev20.ticket.01".into(),
            expires_at: 1_700_000_900,
        };
        let tok = encode_cursor_payload(key, &payload).unwrap();
        let decoded = decode_and_verify_cursor_raw(key, &tok).unwrap();
        assert_eq!(decoded, payload);

        // Wrong key fails closed with Denied.
        assert_eq!(
            decode_and_verify_cursor_raw(b"other-key-32-bytes-0000000000000", &tok),
            Err(MfaError::Denied)
        );

        // Tampered MAC fails closed with Denied.
        let mut tampered = tok.clone();
        let replacement = if tampered.ends_with('0') { '1' } else { '0' };
        tampered.pop();
        tampered.push(replacement);
        assert_eq!(
            decode_and_verify_cursor_raw(key, &tampered),
            Err(MfaError::Denied)
        );

        // Malformed format fails closed with InvalidInput.
        assert_eq!(
            decode_and_verify_cursor_raw(key, "no-dot-token"),
            Err(MfaError::InvalidInput)
        );
    }
}
