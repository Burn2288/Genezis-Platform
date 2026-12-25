//! DEV-34 Wave 2 (S8 ownership): `FC-MOD-PREVIEW` — `CR-09.rule.preview.v1`
//! (strictly read-only dry-run evaluation against `RuleSampleEvent`s using `crate::rules`
//! bounded evaluator; NEVER mutates DB state, durable quota, or outbox counters).
//!
//! Security & domain invariants:
//! - Takes immutable `&RuleEditorState` and ALWAYS returns `RuleEditorOutcome::read_only(...)`
//!   (`mutated == false`), guaranteeing zero durable quota consumption, zero emitted effects,
//!   and zero mutations to rules, audit logs, or commit receipts.
//! - Rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`) and enforces role-free
//!   `RuleEditorCapability::RulePreview` (`mod` allowed, `member` `403`, foreign tenant `404`).
//! - Strictly deserializes requests with `#[serde(deny_unknown_fields)]`, enforces
//!   `rule_version >= 1` and `sample_event_ids.len() <= 20`.
//! - Validates `spec_json` via `crate::rules::syntax::parse_rule` and
//!   `crate::rules::evaluator::validate_compilation`, and evaluates full `Predicate` ASTs
//!   (including bounded RE2 `SafeRegex`) under `crate::rules::limits::Budget`.
//! - Returns exact Frozen D2 4-key result: `{ rule_id, version, state, evaluation }`.
//! - Uses caller-supplied UTC `ctx.now_secs` only; strictly ASCII English; Rust 1.85.0
//!   (edition 2024) clean (zero let-chains, zero reserved `gen` identifiers).

use super::{
    RuleEditorContext, RuleEditorError, RuleEditorOutcome, RuleEditorSecurityReferencesInput,
    RuleEditorWireScope, authz, ensure_not_bootstrap, wrap_ok,
    model::{
        PreviewEvaluationState, RuleEditorCapability, RuleEditorState, RuleLifecycleState,
        RuleSampleEvent, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    rules::{
        evaluator::{self, EvalError},
        limits::{self, Budget},
        model::{Field, Predicate, Scalar, TextField, Trigger},
        regex::{RegexError, SafeRegex},
        syntax,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const MAX_PREVIEW_SAMPLE_EVENTS: usize = 20;

// ============================================================================
// Strict Wire Request Deserializers (`deny_unknown_fields`)
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RulePreviewInput {
    rule_id: String,
    rule_version: u64,
    sample_event_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RulePreviewRequest {
    request_id: String,
    scope: RuleEditorWireScope,
    input: RulePreviewInput,
    #[serde(default)]
    security_references: Option<RuleEditorSecurityReferencesInput>,
}

fn validate_security_references(
    sec_refs: Option<&RuleEditorSecurityReferencesInput>,
) -> Result<(), RuleEditorError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(RuleEditorError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(RuleEditorError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(RuleEditorError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(RuleEditorError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

// ============================================================================
// Bounded Read-Only Predicate Evaluator over `RuleSampleEvent`
// ============================================================================

enum PreviewExpr<'a> {
    Eq(Field, &'a Scalar),
    Contains(TextField, &'a str),
    Regex(TextField, SafeRegex),
    In(TextField, &'a [String]),
    Count(CountCmp, u16),
    All(Vec<PreviewExpr<'a>>),
    Any(Vec<PreviewExpr<'a>>),
    Not(Box<PreviewExpr<'a>>),
}

#[derive(Clone, Copy)]
enum CountCmp {
    Gt,
    Gte,
    Lt,
    Lte,
}

enum SampleFieldValue<'a> {
    Text(&'a str),
    Bool(bool),
    Count(u64),
}

fn compile_preview_expr<'a>(
    node: &'a Predicate,
    depth: usize,
    nodes: &mut usize,
    budget: &mut Budget,
) -> Result<PreviewExpr<'a>, EvalError> {
    budget.spend(1)?;
    limits::visit_node(nodes, depth)?;
    Ok(match node {
        Predicate::Eq { field, value } => PreviewExpr::Eq(*field, value),
        Predicate::Contains { field, value } => PreviewExpr::Contains(*field, value),
        Predicate::Regex { field, value } => {
            let compiled = SafeRegex::compile(value, budget)?;
            PreviewExpr::Regex(*field, compiled)
        }
        Predicate::In { field, value } => PreviewExpr::In(*field, value),
        Predicate::Gt { value, .. } => PreviewExpr::Count(CountCmp::Gt, *value),
        Predicate::Gte { value, .. } => PreviewExpr::Count(CountCmp::Gte, *value),
        Predicate::Lt { value, .. } => PreviewExpr::Count(CountCmp::Lt, *value),
        Predicate::Lte { value, .. } => PreviewExpr::Count(CountCmp::Lte, *value),
        Predicate::All { args } => {
            let mut children = Vec::with_capacity(args.len());
            for arg in args {
                children.push(compile_preview_expr(arg, depth + 1, nodes, budget)?);
            }
            PreviewExpr::All(children)
        }
        Predicate::Any { args } => {
            let mut children = Vec::with_capacity(args.len());
            for arg in args {
                children.push(compile_preview_expr(arg, depth + 1, nodes, budget)?);
            }
            PreviewExpr::Any(children)
        }
        Predicate::Not { arg } => PreviewExpr::Not(Box::new(compile_preview_expr(
            arg,
            depth + 1,
            nodes,
            budget,
        )?)),
    })
}

fn sample_field_value(field: Field, sample: &RuleSampleEvent) -> Option<SampleFieldValue<'_>> {
    match field {
        Field::EventType => Some(SampleFieldValue::Text(sample.event_type.as_str())),
        Field::EventText => sample.event_text.as_deref().map(SampleFieldValue::Text),
        Field::EventContentType => sample.content_type.as_deref().map(SampleFieldValue::Text),
        Field::FactKind => sample.fact_kind.as_deref().map(SampleFieldValue::Text),
        Field::SubjectIsNewcomer => sample.is_newcomer.map(SampleFieldValue::Bool),
        Field::FactNotificationEligible => sample.notification_eligible.map(SampleFieldValue::Bool),
        Field::SubjectIsBot => sample.is_bot.map(SampleFieldValue::Bool),
        Field::FactCount => sample.fact_count.map(SampleFieldValue::Count),
    }
}

fn sample_text_value(field: TextField, sample: &RuleSampleEvent) -> Option<&str> {
    match field {
        TextField::EventType => Some(sample.event_type.as_str()),
        TextField::EventText => sample.event_text.as_deref(),
        TextField::EventContentType => sample.content_type.as_deref(),
        TextField::FactKind => sample.fact_kind.as_deref(),
    }
}

fn exact_text_metered(a: &str, b: &str, budget: &mut Budget) -> Result<bool, EvalError> {
    limits::check_text(a)?;
    budget.spend(1)?;
    if a.len() != b.len() {
        return Ok(false);
    }
    for (ba, bb) in a.bytes().zip(b.bytes()) {
        budget.spend(1)?;
        if ba != bb {
            return Ok(false);
        }
    }
    Ok(true)
}

fn contains_metered(haystack: &str, needle: &str, budget: &mut Budget) -> Result<bool, EvalError> {
    limits::check_text(haystack)?;
    budget.spend(1)?;
    if needle.is_empty() {
        return Ok(true);
    }
    if needle.len() > haystack.len() {
        return Ok(false);
    }
    for start in 0..=haystack.len() - needle.len() {
        budget.spend(1)?;
        let mut same = true;
        for (ha, nb) in haystack.as_bytes()[start..start + needle.len()]
            .iter()
            .zip(needle.as_bytes())
        {
            budget.spend(1)?;
            if ha != nb {
                same = false;
                break;
            }
        }
        if same {
            return Ok(true);
        }
    }
    Ok(false)
}

fn eval_preview_expr(
    expr: &PreviewExpr<'_>,
    sample: &RuleSampleEvent,
    budget: &mut Budget,
) -> Result<bool, EvalError> {
    budget.spend(1)?;
    match expr {
        PreviewExpr::Eq(field, want) => Ok(match (sample_field_value(*field, sample), *want) {
            (Some(SampleFieldValue::Text(got)), Scalar::Text(w)) => {
                exact_text_metered(got, w, budget)?
            }
            (Some(SampleFieldValue::Bool(got)), Scalar::Bool(w)) => got == *w,
            (Some(SampleFieldValue::Count(got)), Scalar::Count(w)) => got == u64::from(*w),
            _ => false,
        }),
        PreviewExpr::Contains(field, needle) => match sample_text_value(*field, sample) {
            Some(got) => contains_metered(got, needle, budget),
            None => Ok(false),
        },
        PreviewExpr::Regex(field, regex) => match sample_text_value(*field, sample) {
            Some(got) => match regex.is_match(got, budget) {
                Ok(matched) => Ok(matched),
                Err(RegexError::Budget) => Err(EvalError::Budget),
                Err(RegexError::Invalid) => Err(EvalError::Budget),
                Err(RegexError::Unsupported) => Err(EvalError::UnsupportedRegex),
            },
            None => Ok(false),
        },
        PreviewExpr::In(field, values) => {
            let Some(got) = sample_text_value(*field, sample) else {
                return Ok(false);
            };
            for want in *values {
                budget.spend(1)?;
                if exact_text_metered(got, want, budget)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        PreviewExpr::Count(cmp, want) => {
            let Some(got) = sample.fact_count else {
                return Ok(false);
            };
            let target = u64::from(*want);
            Ok(match cmp {
                CountCmp::Gt => got > target,
                CountCmp::Gte => got >= target,
                CountCmp::Lt => got < target,
                CountCmp::Lte => got <= target,
            })
        }
        PreviewExpr::Not(arg) => Ok(!eval_preview_expr(arg, sample, budget)?),
        PreviewExpr::All(args) => {
            for arg in args {
                if !eval_preview_expr(arg, sample, budget)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        PreviewExpr::Any(args) => {
            for arg in args {
                if eval_preview_expr(arg, sample, budget)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    }
}

fn trigger_as_str(trigger: Trigger) -> &'static str {
    match trigger {
        Trigger::Message => "MESSAGE",
        Trigger::JoinObserved => "JOIN_OBSERVED",
        Trigger::ModerationFact => "MODERATION_FACT",
    }
}

fn build_preview_response(
    request_id: &str,
    rule_id: &str,
    version: u64,
    state: RuleLifecycleState,
    evaluation: PreviewEvaluationState,
    correlation_id: &str,
) -> RuleEditorOutcome {
    let result = json!({
        "rule_id": rule_id,
        "version": version,
        "state": state.as_str(),
        "evaluation": evaluation.as_str(),
    });
    RuleEditorOutcome::read_only(wrap_ok(request_id, result, correlation_id))
}

// ============================================================================
// `CR-09.rule.preview.v1` Strictly Read-Only Dry-Run Handler
// ============================================================================

/// Handles `CR-09.rule.preview.v1` (`rule.preview`, strictly read-only dry run).
pub fn handle_rule_preview(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    with_samples(authority, rule_editor, ctx, req_val, &rule_editor.sample_events)
}

pub(super) fn with_samples(
    authority: &AuthorityState,
    rule_editor: &RuleEditorState,
    ctx: &RuleEditorContext<'_>,
    req_val: &Value,
    events: &std::collections::BTreeMap<String, RuleSampleEvent>,
) -> Result<RuleEditorOutcome, RuleEditorError> {
    ensure_not_bootstrap(ctx)?;
    if ctx.subject_id.is_empty() {
        return Err(RuleEditorError::unauthenticated("SUBJECT_REQUIRED"));
    }

    let req: RulePreviewRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| RuleEditorError::invalid_request("INVALID_RULE_PREVIEW_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(RuleEditorError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.rule_id) {
        return Err(RuleEditorError::invalid_request_field(
            "RULE_ID_INVALID",
            "input.rule_id",
            "FORMAT",
        ));
    }
    if req.input.rule_version < 1 {
        return Err(RuleEditorError::invalid_request_field(
            "RULE_VERSION_INVALID",
            "input.rule_version",
            "RANGE",
        ));
    }
    if req.input.sample_event_ids.len() > MAX_PREVIEW_SAMPLE_EVENTS {
        return Err(RuleEditorError::invalid_request_field(
            "SAMPLE_EVENT_IDS_LIMIT_EXCEEDED",
            "input.sample_event_ids",
            "RANGE",
        ));
    }
    for sid in &req.input.sample_event_ids {
        if !is_valid_opaque_id(sid) {
            return Err(RuleEditorError::invalid_request_field(
                "SAMPLE_EVENT_ID_INVALID",
                "input.sample_event_ids",
                "FORMAT",
            ));
        }
    }
    validate_security_references(req.security_references.as_ref())?;

    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;

    authz::require_rule_capability(
        authority,
        rule_editor,
        &tenant_id,
        ctx.subject_id,
        RuleEditorCapability::RulePreview,
        ctx.now_secs,
    )?;

    let Some(rule) = rule_editor.rules.get(&req.input.rule_id) else {
        return Err(RuleEditorError::not_found("RULE_NOT_FOUND"));
    };
    if rule.tenant_id != tenant_id {
        return Err(RuleEditorError::not_found("RULE_NOT_FOUND"));
    }
    if let Some(ref srid) = scope_resource_id {
        if rule.resource_id != *srid {
            return Err(RuleEditorError::not_found("RULE_RESOURCE_MISMATCH"));
        }
    }

    let Some(ver_rec) = rule.versions.get(&req.input.rule_version) else {
        return Err(RuleEditorError::not_found("RULE_VERSION_NOT_FOUND"));
    };
    if ver_rec.tenant_id != tenant_id {
        return Err(RuleEditorError::not_found("RULE_VERSION_NOT_FOUND"));
    }

    // Parse & validate RuleSpec strictly using `crate::rules::syntax` + `evaluator::validate_compilation`.
    let spec_bytes = serde_json::to_vec(&ver_rec.spec_json)
        .map_err(|_| RuleEditorError::rule_invalid("RULE_SPEC_SERIALIZE_FAILED"))?;
    let validated = syntax::parse_rule(&spec_bytes)
        .map_err(|_| RuleEditorError::rule_invalid("RULE_SPEC_SYNTAX_INVALID"))?;

    let mut compile_budget = Budget::new();
    match evaluator::validate_compilation(&validated, &mut compile_budget) {
        Ok(()) => {}
        Err(EvalError::Budget) => {
            return Ok(build_preview_response(
                &req.request_id,
                &rule.rule_id,
                ver_rec.version,
                ver_rec.state,
                PreviewEvaluationState::Stopped,
                ctx.correlation_id,
            ));
        }
        Err(EvalError::UnsupportedRegex | EvalError::InvalidInput) => {
            return Err(RuleEditorError::rule_invalid("RULE_SPEC_COMPILE_REJECTED"));
        }
    }

    let spec = validated.spec();

    // Collect matching tenant+resource sample events strictly read-only.
    let samples: Vec<&RuleSampleEvent> = req
        .input
        .sample_event_ids
        .iter()
        .filter_map(|sid| events.get(sid))
        .filter(|s| s.tenant_id == tenant_id && s.resource_id == rule.resource_id)
        .collect();

    if req.input.sample_event_ids.is_empty()
        || samples.is_empty()
        || !spec.enabled
        || ver_rec.state == RuleLifecycleState::Disabled
    {
        return Ok(build_preview_response(
            &req.request_id,
            &rule.rule_id,
            ver_rec.version,
            ver_rec.state,
            PreviewEvaluationState::NotEvaluated,
            ctx.correlation_id,
        ));
    }

    // Compile predicate into bounded preview IR and evaluate against each sample under one shared Budget.
    let mut eval_budget = Budget::new();
    let mut ast_nodes = 0usize;
    let compiled_expr =
        match compile_preview_expr(&spec.predicate, 1, &mut ast_nodes, &mut eval_budget) {
            Ok(expr) => expr,
            Err(EvalError::Budget) => {
                return Ok(build_preview_response(
                    &req.request_id,
                    &rule.rule_id,
                    ver_rec.version,
                    ver_rec.state,
                    PreviewEvaluationState::Stopped,
                    ctx.correlation_id,
                ));
            }
            Err(EvalError::UnsupportedRegex | EvalError::InvalidInput) => {
                return Err(RuleEditorError::rule_invalid("RULE_SPEC_COMPILE_REJECTED"));
            }
        };

    let expected_trigger = trigger_as_str(spec.trigger);
    let mut evaluation = PreviewEvaluationState::NoMatch;

    for sample in samples {
        let sample_trigger = if sample.trigger.is_empty() {
            sample.event_type.as_str()
        } else {
            sample.trigger.as_str()
        };

        let trigger_matches =
            match exact_text_metered(sample_trigger, expected_trigger, &mut eval_budget) {
                Ok(m) => m,
                Err(EvalError::Budget) => {
                    evaluation = PreviewEvaluationState::Stopped;
                    break;
                }
                Err(EvalError::UnsupportedRegex | EvalError::InvalidInput) => {
                    return Err(RuleEditorError::rule_invalid("RULE_PREVIEW_INVALID_SAMPLE"));
                }
            };

        if !trigger_matches {
            continue;
        }

        match eval_preview_expr(&compiled_expr, sample, &mut eval_budget) {
            Ok(true) => {
                evaluation = PreviewEvaluationState::Match;
                break;
            }
            Ok(false) => {}
            Err(EvalError::Budget) => {
                evaluation = PreviewEvaluationState::Stopped;
                break;
            }
            Err(EvalError::UnsupportedRegex | EvalError::InvalidInput) => {
                return Err(RuleEditorError::rule_invalid("RULE_PREVIEW_EVAL_FAILED"));
            }
        }
    }

    if evaluation != PreviewEvaluationState::Stopped && eval_budget.checkpoint().is_err() {
        evaluation = PreviewEvaluationState::Stopped;
    }

    Ok(build_preview_response(
        &req.request_id,
        &rule.rule_id,
        ver_rec.version,
        ver_rec.state,
        evaluation,
        ctx.correlation_id,
    ))
}

// ============================================================================
// Unit Tests (`FC-MOD-PREVIEW` Dry-Run, AST Operators, Side-Effect-Free & RBAC)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Role, Status},
        core_ops::{
            entry::model::RESOURCE_ALPHA_PRIMARY,
            rule_editor::model::{
                DEV34_SEED_TS_SECS, RuleRecord, RuleVersionRecord, SAMPLE_FACT_SPAM,
                SAMPLE_JOIN_BOT, SAMPLE_MSG_CLEAN_CHAT, SAMPLE_MSG_PROMO_LINK, SEED_RULE_LINKS_ID,
                SEED_RULE_SPAM_DISABLE_ID, seed_dev34_fixtures,
            },
        },
    };
    use std::collections::BTreeMap;

    const NOW: i64 = DEV34_SEED_TS_SECS + 500;
    const OWNER_ID: &str = "subj-dev25-owner";
    const MOD_ID: &str = "subj-dev25-mod";
    const MEMBER_ID: &str = "subj-dev25-member";
    const FOREIGN_ID: &str = "subj-dev25-foreign";

    fn make_ctx(
        subject_id: &'static str,
        purpose: &'static str,
        now_secs: i64,
    ) -> RuleEditorContext<'static> {
        RuleEditorContext {
            subject_id,
            session_id: "sess-rule-prev-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 3_600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-rule-prev-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded() -> (AuthorityState, RuleEditorState) {
        let mut authority = AuthorityState::default();
        authority.memberships.insert(
            "mem-alpha-member-prev".to_owned(),
            Membership {
                id: "mem-alpha-member-prev".to_owned(),
                project_id: "proj-alpha".to_owned(),
                subject_id: MEMBER_ID.to_owned(),
                role: Role::Member,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        let mut rule_editor = RuleEditorState::default();
        seed_dev34_fixtures(&mut rule_editor, DEV34_SEED_TS_SECS);
        (authority, rule_editor)
    }

    fn preview_req(
        tenant_id: &str,
        rule_id: &str,
        rule_version: u64,
        sample_event_ids: &[&str],
    ) -> Value {
        json!({
            "request_id": "req-prev-1",
            "scope": { "kind": "TENANT", "tenant_id": tenant_id },
            "input": {
                "rule_id": rule_id,
                "rule_version": rule_version,
                "sample_event_ids": sample_event_ids,
            }
        })
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn ft2012_warning_guard_distinguishes_equal_flood_counts_without_dispatch() {
        let (authority, mut editor) = seeded();
        let ctx = make_ctx(OWNER_ID, "STANDARD", NOW);
        let samples = super::super::personal_samples("proj-alpha", RESOURCE_ALPHA_PRIMARY);
        let spec = &mut editor.rules.get_mut(SEED_RULE_LINKS_ID).unwrap()
            .versions.get_mut(&2).unwrap().spec_json;
        spec["trigger"] = json!("MODERATION_FACT");
        spec["predicate"] = json!({"op":"all","args":[
            {"op":"gt","field":"fact.count","value":5},
            {"op":"eq","field":"fact.notificationEligible","value":true}
        ]});
        spec["actions"] = json!([{"type":"warn"}]);
        let before = editor.clone();
        for (id, expected) in [("sample-flood", "MATCH"), ("sample-flood-suppressed", "NO_MATCH")] {
            assert_eq!(samples[id].fact_count, Some(8));
            let request = preview_req("proj-alpha", SEED_RULE_LINKS_ID, 2, &[id]);
            let result = with_samples(&authority, &editor, &ctx, &request, &samples).unwrap();
            assert!(!result.mutated);
            assert_eq!(result.envelope["result"]["evaluation"], expected);
            assert_eq!(result.envelope["result"].as_object().unwrap().len(), 4);
        }
        assert!(editor == before);
    }

    #[test]
    fn preview_matches_promo_link_and_nested_all_regex_newcomer_with_zero_side_effects() {
        let (authority, mut rule_editor) = seeded();
        let owner_ctx = make_ctx(OWNER_ID, "STANDARD", NOW);

        // 1. Seeded rule matches sample-msg-promo-link and does not match sample-msg-clean-chat.
        let snapshot_before = rule_editor.clone();
        let req_match = preview_req("proj-alpha", SEED_RULE_LINKS_ID, 2, &[SAMPLE_MSG_PROMO_LINK]);
        let out_match = handle_rule_preview(&authority, &rule_editor, &owner_ctx, &req_match)
            .expect("promo link preview ok");
        assert!(!out_match.mutated, "preview must be strictly read-only");
        assert_eq!(out_match.envelope["result"]["rule_id"], SEED_RULE_LINKS_ID);
        assert_eq!(out_match.envelope["result"]["version"], 2);
        assert_eq!(out_match.envelope["result"]["state"], "PUBLISHED");
        assert_eq!(out_match.envelope["result"]["evaluation"], "MATCH");
        assert_eq!(
            out_match.envelope["result"].as_object().unwrap().len(),
            4,
            "exact Frozen D2 4-key result"
        );

        let req_nomatch =
            preview_req("proj-alpha", SEED_RULE_LINKS_ID, 2, &[SAMPLE_MSG_CLEAN_CHAT]);
        let out_nomatch = handle_rule_preview(&authority, &rule_editor, &owner_ctx, &req_nomatch)
            .expect("clean chat preview ok");
        assert!(!out_nomatch.mutated);
        assert_eq!(out_nomatch.envelope["result"]["evaluation"], "NO_MATCH");

        // Side-effect-free proof across quota, effects, rules, and audit log.
        assert_eq!(rule_editor, snapshot_before);
        assert_eq!(rule_editor.durable_quota_used, 0);
        assert_eq!(rule_editor.effects_emitted_count, 0);
        assert!(rule_editor.audit_log.is_empty());

        // 2. Nested `all` + `regex` + `eq(subject.isNewcomer, true)` rule matches promo link.
        let nested_rule_id = "rule-alpha-nested-regex";
        let nested_spec = json!({
            "ruleId": nested_rule_id,
            "tenantId": "proj-alpha",
            "resourceId": RESOURCE_ALPHA_PRIMARY,
            "version": 1,
            "enabled": true,
            "trigger": "MESSAGE",
            "predicate": {
                "op": "all",
                "args": [
                    { "op": "regex", "field": "event.text", "value": "http://[a-z]+\\.invalid" },
                    { "op": "eq", "field": "subject.isNewcomer", "value": true },
                    { "op": "not", "arg": { "op": "eq", "field": "subject.isBot", "value": true } }
                ]
            },
            "actions": [{ "type": "warn" }],
            "limitsVersion": 2,
            "priority": 100
        });
        let mut nested_versions = BTreeMap::new();
        nested_versions.insert(
            1,
            RuleVersionRecord {
                rule_id: nested_rule_id.to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                state: RuleLifecycleState::Draft,
                spec_json: nested_spec,
                saved_at_secs: NOW,
                updated_by: OWNER_ID.to_owned(),
                rolled_back_from_version: None,
            },
        );
        rule_editor.rules.insert(
            nested_rule_id.to_owned(),
            RuleRecord {
                rule_id: nested_rule_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                current_version: 1,
                latest_state: RuleLifecycleState::Draft,
                published_version: None,
                versions: nested_versions,
            },
        );

        let req_nested_match =
            preview_req("proj-alpha", nested_rule_id, 1, &[SAMPLE_MSG_PROMO_LINK]);
        let out_nested =
            handle_rule_preview(&authority, &rule_editor, &owner_ctx, &req_nested_match)
                .expect("nested regex match ok");
        assert_eq!(out_nested.envelope["result"]["evaluation"], "MATCH");
        assert_eq!(out_nested.envelope["result"]["state"], "DRAFT");

        let req_nested_clean =
            preview_req("proj-alpha", nested_rule_id, 1, &[SAMPLE_MSG_CLEAN_CHAT]);
        let out_nested_clean =
            handle_rule_preview(&authority, &rule_editor, &owner_ctx, &req_nested_clean)
                .expect("nested clean ok");
        assert_eq!(out_nested_clean.envelope["result"]["evaluation"], "NO_MATCH");

        // Trigger mismatch (JOIN_OBSERVED vs MESSAGE) -> NO_MATCH.
        let req_wrong_trigger = preview_req("proj-alpha", nested_rule_id, 1, &[SAMPLE_JOIN_BOT]);
        let out_wrong_trig =
            handle_rule_preview(&authority, &rule_editor, &owner_ctx, &req_wrong_trigger)
                .expect("trigger mismatch ok");
        assert_eq!(out_wrong_trig.envelope["result"]["evaluation"], "NO_MATCH");

        // Seeded MODERATION_FACT rule matches SAMPLE_FACT_SPAM.
        let req_fact =
            preview_req("proj-alpha", SEED_RULE_SPAM_DISABLE_ID, 2, &[SAMPLE_FACT_SPAM]);
        let out_fact = handle_rule_preview(&authority, &rule_editor, &owner_ctx, &req_fact)
            .expect("fact match ok");
        assert_eq!(out_fact.envelope["result"]["evaluation"], "MATCH");
    }

    #[test]
    fn preview_not_evaluated_for_empty_samples_or_disabled_rule_and_stopped_on_budget() {
        let (authority, mut rule_editor) = seeded();
        let owner_ctx = make_ctx(OWNER_ID, "STANDARD", NOW);

        // 1. Empty sample_event_ids -> NOT_EVALUATED.
        let req_empty = preview_req("proj-alpha", SEED_RULE_LINKS_ID, 2, &[]);
        let out_empty = handle_rule_preview(&authority, &rule_editor, &owner_ctx, &req_empty)
            .expect("empty samples ok");
        assert!(!out_empty.mutated);
        assert_eq!(out_empty.envelope["result"]["evaluation"], "NOT_EVALUATED");

        // 2. Disabled rule version -> NOT_EVALUATED even with matching sample.
        rule_editor
            .rules
            .get_mut(SEED_RULE_SPAM_DISABLE_ID)
            .expect("spam rule")
            .versions
            .get_mut(&2)
            .expect("v2")
            .state = RuleLifecycleState::Disabled;
        let req_disabled =
            preview_req("proj-alpha", SEED_RULE_SPAM_DISABLE_ID, 2, &[SAMPLE_FACT_SPAM]);
        let out_disabled = handle_rule_preview(&authority, &rule_editor, &owner_ctx, &req_disabled)
            .expect("disabled rule preview ok");
        assert_eq!(out_disabled.envelope["result"]["state"], "DISABLED");
        assert_eq!(
            out_disabled.envelope["result"]["evaluation"],
            "NOT_EVALUATED"
        );

        // 3. Budget exhaustion -> STOPPED cleanly without panic or side effects.
        let heavy_rule_id = "rule-alpha-budget-stop";
        let heavy_spec = json!({
            "ruleId": heavy_rule_id,
            "tenantId": "proj-alpha",
            "resourceId": RESOURCE_ALPHA_PRIMARY,
            "version": 1,
            "enabled": true,
            "trigger": "MESSAGE",
            "predicate": {
                "op": "regex",
                "field": "event.text",
                "value": "a*a*a*a*a*b"
            },
            "actions": [{ "type": "warn" }],
            "limitsVersion": 2,
            "priority": 10
        });
        let mut heavy_versions = BTreeMap::new();
        heavy_versions.insert(
            1,
            RuleVersionRecord {
                rule_id: heavy_rule_id.to_owned(),
                version: 1,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                state: RuleLifecycleState::Draft,
                spec_json: heavy_spec,
                saved_at_secs: NOW,
                updated_by: OWNER_ID.to_owned(),
                rolled_back_from_version: None,
            },
        );
        rule_editor.rules.insert(
            heavy_rule_id.to_owned(),
            RuleRecord {
                rule_id: heavy_rule_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                current_version: 1,
                latest_state: RuleLifecycleState::Draft,
                published_version: None,
                versions: heavy_versions,
            },
        );
        rule_editor.sample_events.insert(
            "sample-msg-budget-max".to_owned(),
            RuleSampleEvent {
                id: "sample-msg-budget-max".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                trigger: "MESSAGE".to_owned(),
                event_type: "MESSAGE".to_owned(),
                event_text: Some("a".repeat(4096)),
                content_type: None,
                fact_kind: None,
                fact_count: None,
                notification_eligible: None,
                is_newcomer: None,
                is_bot: None,
            },
        );
        let req_budget = preview_req(
            "proj-alpha",
            heavy_rule_id,
            1,
            &["sample-msg-budget-max"],
        );
        let out_budget = handle_rule_preview(&authority, &rule_editor, &owner_ctx, &req_budget)
            .expect("budget exhausted returns STOPPED");
        assert!(!out_budget.mutated);
        assert_eq!(out_budget.envelope["result"]["evaluation"], "STOPPED");
    }

    #[test]
    fn preview_rbac_allows_mod_forbids_member_isolates_foreign_and_rejects_bootstrap() {
        let (authority, rule_editor) = seeded();
        let req = preview_req("proj-alpha", SEED_RULE_LINKS_ID, 2, &[SAMPLE_MSG_PROMO_LINK]);

        // 1. Moderator holds RulePreview -> 200 OK MATCH.
        let mod_ctx = make_ctx(MOD_ID, "STANDARD", NOW);
        let out_mod = handle_rule_preview(&authority, &rule_editor, &mod_ctx, &req)
            .expect("moderator preview allowed");
        assert!(!out_mod.mutated);
        assert_eq!(out_mod.envelope["result"]["evaluation"], "MATCH");

        // 2. Member in proj-alpha lacks RulePreview -> 403 FORBIDDEN.
        let member_ctx = make_ctx(MEMBER_ID, "STANDARD", NOW);
        let err_member = handle_rule_preview(&authority, &rule_editor, &member_ctx, &req)
            .expect_err("member forbidden");
        assert_eq!(err_member.status, 403);

        // 3. Foreign owner on proj-alpha -> 404 NOT_FOUND.
        let foreign_ctx = make_ctx(FOREIGN_ID, "STANDARD", NOW);
        let err_foreign = handle_rule_preview(&authority, &rule_editor, &foreign_ctx, &req)
            .expect_err("foreign tenant isolated");
        assert_eq!(err_foreign.status, 404);

        // 4. Bootstrap session -> 403 FORBIDDEN.
        let boot_ctx = make_ctx(OWNER_ID, "BOOTSTRAP_RESTRICTED", NOW);
        let err_boot = handle_rule_preview(&authority, &rule_editor, &boot_ctx, &req)
            .expect_err("bootstrap forbidden");
        assert_eq!(err_boot.status, 403);
    }
}
