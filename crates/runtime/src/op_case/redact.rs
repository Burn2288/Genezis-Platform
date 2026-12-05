//! Fail-closed allowlist redaction and wire-safety guards for DEV-21 OP diagnostics.
//! Unknown components map to `Other`; unregistered codes and unsafe IDs are omitted.
#![allow(dead_code)]

use super::model::{MAX_DIAGNOSTIC_WIRE_BYTES, MAX_OP_ID_LEN};
use crate::mfa::shared::{MfaError, MfaResult};
use serde::{Deserialize, Serialize};

const MAX_DIAGNOSTIC_TOKEN_LEN: usize = 64;

const SENSITIVE_WIRE_PATTERNS_LOWER: &[&str] = &[
    "postgresql://",
    "postgres://",
    "-----begin",
    "private key",
    "authorization:",
    "cookie:",
    "staff_only",
    "secret_hash",
    "init_secret",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DiagnosticComponent {
    Support,
    Inbox,
    Outbox,
    Rules,
    Automation,
    Authority,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DiagnosticSeverity {
    Info,
    Warn,
    Error,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DiagnosticResult {
    Ok,
    Denied,
    Failed,
    Unknown,
}

pub(crate) const ALLOWED_DIAGNOSTIC_CODES: &[&str] = &[
    "SUPPORT_TICKET_OPEN",
    "SUPPORT_TICKET_LIFECYCLE",
    "SUPPORT_APPEAL_BASIS",
    "INBOX_EVENT_OBSERVED",
    "OUTBOX_OPERATION_STATE",
    "RULES_EVALUATION_RESULT",
    "AUTOMATION_BUDGET_STATE",
    "AUTHORITY_CHECK_EVENT",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RawDiagnosticCandidate {
    pub(crate) id: String,
    pub(crate) occurred_at: i64,
    pub(crate) component: String,
    pub(crate) code: String,
    pub(crate) severity: DiagnosticSeverity,
    pub(crate) result: DiagnosticResult,
    pub(crate) resource_id: Option<String>,
    pub(crate) operation_state: Option<String>,
    pub(crate) attempt_state: Option<String>,
    pub(crate) error_class: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpDiagnosticRow {
    pub(crate) diagnostic_id: String,
    pub(crate) occurred_at: i64,
    pub(crate) component: DiagnosticComponent,
    pub(crate) code: String,
    pub(crate) severity: DiagnosticSeverity,
    pub(crate) result: DiagnosticResult,
    pub(crate) resource_id: Option<String>,
    pub(crate) operation_state: Option<String>,
    pub(crate) attempt_state: Option<String>,
    pub(crate) error_class: Option<String>,
}

fn map_component(component: &str) -> DiagnosticComponent {
    if component.eq_ignore_ascii_case("SUPPORT") {
        DiagnosticComponent::Support
    } else if component.eq_ignore_ascii_case("INBOX") {
        DiagnosticComponent::Inbox
    } else if component.eq_ignore_ascii_case("OUTBOX") {
        DiagnosticComponent::Outbox
    } else if component.eq_ignore_ascii_case("RULES") {
        DiagnosticComponent::Rules
    } else if component.eq_ignore_ascii_case("AUTOMATION") {
        DiagnosticComponent::Automation
    } else if component.eq_ignore_ascii_case("AUTHORITY") {
        DiagnosticComponent::Authority
    } else {
        DiagnosticComponent::Other
    }
}

fn is_safe_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-')
}

fn contains_sensitive_pattern(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    SENSITIVE_WIRE_PATTERNS_LOWER
        .iter()
        .any(|pattern| lower.contains(pattern))
}

fn is_valid_diagnostic_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_OP_ID_LEN
        && id.bytes().all(is_safe_token_byte)
        && !contains_sensitive_pattern(id)
}

fn sanitize_optional_token(value: Option<String>) -> Option<String> {
    let token = value?;
    if token.is_empty()
        || token.len() > MAX_DIAGNOSTIC_TOKEN_LEN
        || !token.bytes().all(is_safe_token_byte)
        || contains_sensitive_pattern(&token)
    {
        return None;
    }
    Some(token)
}

fn json_escaped_inner(value: &str) -> Option<String> {
    let quoted = serde_json::to_string(value).ok()?;
    let inner = quoted.strip_prefix('"')?.strip_suffix('"')?;
    Some(inner.to_owned())
}

pub(crate) fn redact_candidate(raw: RawDiagnosticCandidate) -> Option<OpDiagnosticRow> {
    let allowed_code = ALLOWED_DIAGNOSTIC_CODES
        .iter()
        .copied()
        .find(|&code| code == raw.code.as_str())?;

    if !is_valid_diagnostic_id(&raw.id) {
        return None;
    }

    let component = map_component(raw.component.as_str());

    Some(OpDiagnosticRow {
        diagnostic_id: raw.id,
        occurred_at: raw.occurred_at,
        component,
        code: allowed_code.to_owned(),
        severity: raw.severity,
        result: raw.result,
        resource_id: sanitize_optional_token(raw.resource_id),
        operation_state: sanitize_optional_token(raw.operation_state),
        attempt_state: sanitize_optional_token(raw.attempt_state),
        error_class: sanitize_optional_token(raw.error_class),
    })
}

pub(crate) fn assert_redacted_wire_safe(
    wire_json: &[u8],
    forbidden_values: &[&str],
) -> MfaResult<()> {
    if wire_json.len() > MAX_DIAGNOSTIC_WIRE_BYTES || wire_json.contains(&0) {
        return Err(MfaError::InvalidInput);
    }

    let wire_text = std::str::from_utf8(wire_json).map_err(|_| MfaError::InvalidInput)?;

    if contains_sensitive_pattern(wire_text) {
        return Err(MfaError::Denied);
    }

    for &forbidden in forbidden_values {
        if forbidden.is_empty() {
            continue;
        }
        if wire_text.contains(forbidden) {
            return Err(MfaError::Denied);
        }
        if let Some(escaped) = json_escaped_inner(forbidden) {
            if !escaped.is_empty() && escaped != forbidden && wire_text.contains(&escaped) {
                return Err(MfaError::Denied);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_candidate(component: &str, code: &str) -> RawDiagnosticCandidate {
        RawDiagnosticCandidate {
            id: "diag:support:ticket-1".to_owned(),
            occurred_at: 1_700_000_000,
            component: component.to_owned(),
            code: code.to_owned(),
            severity: DiagnosticSeverity::Info,
            result: DiagnosticResult::Ok,
            resource_id: Some("res.chat.100".to_owned()),
            operation_state: Some("Open".to_owned()),
            attempt_state: Some("ObservedActive".to_owned()),
            error_class: Some("NONE".to_owned()),
        }
    }

    #[test]
    fn unknown_component_maps_to_other_and_known_components_are_case_insensitive() {
        let cases = [
            ("SUPPORT", DiagnosticComponent::Support),
            ("support", DiagnosticComponent::Support),
            ("InBoX", DiagnosticComponent::Inbox),
            ("outbox", DiagnosticComponent::Outbox),
            ("Rules", DiagnosticComponent::Rules),
            ("AUTOMATION", DiagnosticComponent::Automation),
            ("authority", DiagnosticComponent::Authority),
            ("UNREGISTERED_SUBSYSTEM", DiagnosticComponent::Other),
            ("support ", DiagnosticComponent::Other),
            ("", DiagnosticComponent::Other),
        ];

        for (raw_component, expected) in cases {
            let row = redact_candidate(sample_candidate(raw_component, "SUPPORT_TICKET_OPEN"))
                .expect("allowlisted code with valid id must produce a row");
            assert_eq!(row.component, expected);
        }

        let other_row =
            redact_candidate(sample_candidate("secret_internal_service", "SUPPORT_TICKET_OPEN"))
                .expect("unknown component maps cleanly to Other");
        let wire = serde_json::to_string(&other_row).expect("row must serialize");
        assert!(wire.contains("\"component\":\"OTHER\""));
        assert!(!wire.contains("secret_internal_service"));
    }

    #[test]
    fn unregistered_code_is_omitted_and_allowlisted_codes_are_preserved() {
        for &code in ALLOWED_DIAGNOSTIC_CODES {
            let row = redact_candidate(sample_candidate("SUPPORT", code))
                .expect("every allowlisted diagnostic code must be preserved");
            assert_eq!(row.code, code);
        }

        for bad_code in [
            "UNREGISTERED_CODE",
            "support_ticket_open",
            "SUPPORT_TICKET_OPEN ",
            "",
            "RAW_DB_TRACE",
        ] {
            assert_eq!(
                redact_candidate(sample_candidate("SUPPORT", bad_code)),
                None,
                "unregistered code must be strictly omitted"
            );
        }
    }

    #[test]
    fn invalid_ids_omit_rows_and_unsafe_optional_tokens_are_dropped() {
        let max_len_id = "a".repeat(MAX_OP_ID_LEN);
        let mut ok_candidate = sample_candidate("INBOX", "INBOX_EVENT_OBSERVED");
        ok_candidate.id = max_len_id.clone();
        let ok_row = redact_candidate(ok_candidate).expect("max-length safe id must succeed");
        assert_eq!(ok_row.diagnostic_id, max_len_id);

        for bad_id in [
            String::new(),
            "a".repeat(MAX_OP_ID_LEN + 1),
            "bad id with space".to_owned(),
            "bad\nid".to_owned(),
            "bad\0id".to_owned(),
            "bad/slash".to_owned(),
            "bad@at".to_owned(),
            "bad=eq".to_owned(),
            "STAFF_ONLY".to_owned(),
            "-----BEGIN".to_owned(),
        ] {
            let mut candidate = sample_candidate("INBOX", "INBOX_EVENT_OBSERVED");
            candidate.id = bad_id;
            assert_eq!(redact_candidate(candidate), None);
        }

        let mut unsafe_opts = sample_candidate("OUTBOX", "OUTBOX_OPERATION_STATE");
        unsafe_opts.resource_id = Some("res with spaces".to_owned());
        unsafe_opts.operation_state = Some("postgresql://u:p@host/db".to_owned());
        unsafe_opts.attempt_state = Some("user@example.com".to_owned());
        unsafe_opts.error_class = Some("token=secret".to_owned());
        let row = redact_candidate(unsafe_opts).expect("row stays valid when unsafe options drop");
        assert_eq!(row.resource_id, None);
        assert_eq!(row.operation_state, None);
        assert_eq!(row.attempt_state, None);
        assert_eq!(row.error_class, None);

        let mut more_unsafe_opts = sample_candidate("RULES", "RULES_EVALUATION_RESULT");
        more_unsafe_opts.resource_id = Some("r".repeat(MAX_DIAGNOSTIC_TOKEN_LEN + 1));
        more_unsafe_opts.operation_state = Some("STAFF_ONLY".to_owned());
        more_unsafe_opts.attempt_state = Some("secret_hash_v1".to_owned());
        more_unsafe_opts.error_class = Some(String::new());
        let row2 = redact_candidate(more_unsafe_opts).expect("row stays valid");
        assert_eq!(row2.resource_id, None);
        assert_eq!(row2.operation_state, None);
        assert_eq!(row2.attempt_state, None);
        assert_eq!(row2.error_class, None);

        let wire = serde_json::to_vec(&ok_row).expect("serialize row");
        let restored: OpDiagnosticRow = serde_json::from_slice(&wire).expect("deserialize row");
        assert_eq!(ok_row, restored);
        assert!(
            serde_json::from_str::<OpDiagnosticRow>(
                r#"{"diagnostic_id":"d1","occurred_at":1,"component":"SUPPORT","code":"SUPPORT_TICKET_OPEN","severity":"INFO","result":"OK","resource_id":null,"operation_state":null,"attempt_state":null,"error_class":null,"extra":1}"#
            )
            .is_err()
        );
    }

    #[test]
    fn wire_safe_accepts_redacted_payload_and_rejects_leaks_and_bounds() {
        let row = redact_candidate(sample_candidate("AUTHORITY", "AUTHORITY_CHECK_EVENT"))
            .expect("valid row");
        let wire = serde_json::to_vec(&row).expect("serialize row");
        assert!(
            assert_redacted_wire_safe(
                &wire,
                &[
                    "",
                    "private participant ticket text",
                    "internal staff note",
                    "tg_subject_42",
                ]
            )
            .is_ok()
        );

        assert_eq!(
            assert_redacted_wire_safe(
                br#"{"note":"private participant ticket text"}"#,
                &["private participant ticket text"]
            ),
            Err(MfaError::Denied)
        );

        assert_eq!(
            assert_redacted_wire_safe(
                br#"{"note":"line1\n\"quoted\" secret"}"#,
                &["line1\n\"quoted\" secret"]
            ),
            Err(MfaError::Denied)
        );

        for leaky_payload in [
            "postgresql://user:pass@dev10-s4-db:5432/genezis",
            "postgres://user:pass@localhost/db",
            "-----BEGIN RSA PRIVATE KEY-----",
            "contains PRIVATE KEY material",
            "Authorization: Bearer abc",
            "Cookie: sid=xyz",
            "visibility: STAFF_ONLY",
            "field secret_hash leaked",
            "field init_secret leaked",
        ] {
            let payload = format!(r#"{{"x":"{leaky_payload}"}}"#);
            assert_eq!(
                assert_redacted_wire_safe(payload.as_bytes(), &[]),
                Err(MfaError::Denied),
                "sensitive pattern must be rejected: {leaky_payload}"
            );
        }

        let exact_limit = vec![b' '; MAX_DIAGNOSTIC_WIRE_BYTES];
        assert!(assert_redacted_wire_safe(&exact_limit, &[]).is_ok());

        let over_limit = vec![b' '; MAX_DIAGNOSTIC_WIRE_BYTES + 1];
        assert_eq!(
            assert_redacted_wire_safe(&over_limit, &[]),
            Err(MfaError::InvalidInput)
        );

        assert_eq!(
            assert_redacted_wire_safe(b"{\"ok\":true}\0", &[]),
            Err(MfaError::InvalidInput)
        );

        assert_eq!(
            assert_redacted_wire_safe(&[0xff, 0xfe], &[]),
            Err(MfaError::InvalidInput)
        );
    }
}
