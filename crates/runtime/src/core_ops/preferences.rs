//! DEV-25 S7: Durable RU/EN locale & reduced-motion user preferences (`CR-02.preferences.{read,update}.v1`).
//! Persisted inside `MfaState::preferences` (`dev11_mfa.state`).
//! Never grants or alters capabilities; `GLOBAL_OWNER` scope always derives `scope_owner`
//! strictly from the server-authenticated `subject_id`.
//! No ambient chrono clock calls; callers pass authoritative `now_secs`.
#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

const MAX_OPAQUE_ID_LEN: usize = 128;
const PREF_UPDATE_DIGEST_DOMAIN: &[u8] = b"DEV25_PREFS_UPDATE_V1\0";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreferencesState {
    #[serde(default)]
    pub records: BTreeMap<String, PreferenceRecord>,
    #[serde(default)]
    pub idempotency: BTreeMap<String, StoredPrefIdempotency>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreferenceRecord {
    pub scope_kind: String,  // "TENANT" | "GLOBAL_OWNER"
    pub scope_owner: String, // tenant_id for TENANT; server subject_id for GLOBAL_OWNER
    pub subject_id: String,
    pub locale: String, // "ru" | "en"
    pub reduced_motion: bool,
    pub version: u64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredPrefIdempotency {
    pub payload_sha256: String,
    pub locale: String,
    pub reduced_motion: bool,
    pub version: u64,
    pub recorded_at_secs: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PrefFieldError {
    pub field: String,
    pub reason: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrefError {
    pub status: u16,
    pub code: &'static str,
    pub retryable: bool,
    pub field_errors: Vec<PrefFieldError>,
}

impl PrefError {
    pub fn invalid_request(field: &str, reason: &'static str) -> Self {
        Self {
            status: 400,
            code: "INVALID_REQUEST",
            retryable: false,
            field_errors: vec![PrefFieldError {
                field: field.to_owned(),
                reason,
            }],
        }
    }

    pub fn unauthenticated() -> Self {
        Self {
            status: 401,
            code: "UNAUTHENTICATED",
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub fn forbidden() -> Self {
        Self {
            status: 403,
            code: "FORBIDDEN",
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub fn version_conflict() -> Self {
        Self {
            status: 409,
            code: "VERSION_CONFLICT",
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    pub fn idempotency_conflict() -> Self {
        Self {
            status: 409,
            code: "IDEMPOTENCY_CONFLICT",
            retryable: false,
            field_errors: Vec::new(),
        }
    }

    /// Formats a closed error envelope matching `CR-02.preferences.*.schema.json#/$defs/error`.
    pub fn to_error_envelope(&self, correlation_id: &str) -> Value {
        let mut obj = Map::new();
        obj.insert("code".to_owned(), json!(self.code));
        obj.insert("correlation_id".to_owned(), json!(correlation_id));
        obj.insert("retryable".to_owned(), json!(self.retryable));
        if !self.field_errors.is_empty() {
            let capped: Vec<&PrefFieldError> = self.field_errors.iter().take(20).collect();
            obj.insert("field_errors".to_owned(), json!(capped));
        }
        Value::Object(obj)
    }
}

impl fmt::Display for PrefError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code)
    }
}

impl Error for PrefError {}

/// Wraps a `CR-02.preferences.{read,update}.v1` inner result object into the closed
/// contract manifest 2 result envelope (`{ request_id, result, correlation_id }`).
pub fn wrap_preferences_result_envelope(
    request_id: &str,
    result: Value,
    correlation_id: &str,
) -> Value {
    json!({
        "request_id": request_id,
        "result": result,
        "correlation_id": correlation_id,
    })
}

struct ResolvedPrefScope {
    scope_kind: String,
    scope_owner: String,
    record_key: String,
}

fn validate_opaque_str<'a>(
    value: Option<&'a Value>,
    field: &str,
) -> Result<&'a str, PrefError> {
    let Some(raw) = value else {
        return Err(PrefError::invalid_request(field, "REQUIRED"));
    };
    let Some(text) = raw.as_str() else {
        return Err(PrefError::invalid_request(field, "TYPE"));
    };
    let char_count = text.chars().count();
    if char_count == 0 || char_count > MAX_OPAQUE_ID_LEN {
        return Err(PrefError::invalid_request(field, "RANGE"));
    }
    if text.chars().any(char::is_control) {
        return Err(PrefError::invalid_request(field, "FORMAT"));
    }
    Ok(text)
}

fn validate_subject_id(subject_id: &str) -> Result<(), PrefError> {
    let count = subject_id.chars().count();
    if count == 0 || count > MAX_OPAQUE_ID_LEN || subject_id.chars().any(char::is_control) {
        return Err(PrefError::unauthenticated());
    }
    Ok(())
}

fn validate_security_references(val: &Value) -> Result<(), PrefError> {
    let Some(obj) = val.as_object() else {
        return Err(PrefError::invalid_request("security_references", "TYPE"));
    };
    for (k, v) in obj {
        match k.as_str() {
            "proof_id" => {
                let _ = validate_opaque_str(Some(v), "security_references.proof_id")?;
            }
            "jit_id" => {
                let _ = validate_opaque_str(Some(v), "security_references.jit_id")?;
            }
            "approval_ids" => {
                let Some(arr) = v.as_array() else {
                    return Err(PrefError::invalid_request(
                        "security_references.approval_ids",
                        "TYPE",
                    ));
                };
                if arr.is_empty() || arr.len() > 2 {
                    return Err(PrefError::invalid_request(
                        "security_references.approval_ids",
                        "RANGE",
                    ));
                }
                let mut seen = BTreeSet::new();
                for item in arr {
                    let s = validate_opaque_str(Some(item), "security_references.approval_ids")?;
                    if !seen.insert(s) {
                        return Err(PrefError::invalid_request(
                            "security_references.approval_ids",
                            "FORMAT",
                        ));
                    }
                }
            }
            _ => {
                return Err(PrefError::invalid_request(
                    &format!("security_references.{k}"),
                    "UNKNOWN_FIELD",
                ));
            }
        }
    }
    Ok(())
}

fn parse_and_resolve_scope(
    scope_val: Option<&Value>,
    subject_id: &str,
) -> Result<ResolvedPrefScope, PrefError> {
    let Some(raw) = scope_val else {
        return Err(PrefError::invalid_request("scope", "REQUIRED"));
    };
    let Some(obj) = raw.as_object() else {
        return Err(PrefError::invalid_request("scope", "TYPE"));
    };
    let kind = validate_opaque_str(obj.get("kind"), "scope.kind")?;
    match kind {
        "TENANT" => {
            for key in obj.keys() {
                if !matches!(key.as_str(), "kind" | "tenant_id" | "resource_id") {
                    return Err(PrefError::invalid_request(
                        &format!("scope.{key}"),
                        "UNKNOWN_FIELD",
                    ));
                }
            }
            let tenant_id = validate_opaque_str(obj.get("tenant_id"), "scope.tenant_id")?;
            if let Some(res_val) = obj.get("resource_id") {
                let _ = validate_opaque_str(Some(res_val), "scope.resource_id")?;
            }
            Ok(ResolvedPrefScope {
                scope_kind: "TENANT".to_owned(),
                scope_owner: tenant_id.to_owned(),
                record_key: format!("TENANT:{tenant_id}:{subject_id}"),
            })
        }
        "GLOBAL_OWNER" => {
            for key in obj.keys() {
                if key != "kind" {
                    return Err(PrefError::invalid_request(
                        &format!("scope.{key}"),
                        "UNKNOWN_FIELD",
                    ));
                }
            }
            Ok(ResolvedPrefScope {
                scope_kind: "GLOBAL_OWNER".to_owned(),
                scope_owner: subject_id.to_owned(),
                record_key: format!("GLOBAL_OWNER:{subject_id}:{subject_id}"),
            })
        }
        _ => Err(PrefError::invalid_request("scope.kind", "FORMAT")),
    }
}

fn normalize_fallback_locale(default_community_locale: Option<&str>) -> &'static str {
    match default_community_locale {
        Some("en") => "en",
        Some("ru") => "ru",
        _ => "ru",
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn idempotency_composite_key(record_key: &str, idempotency_key: &str) -> String {
    format!(
        "{}:{record_key}:{}:{idempotency_key}",
        record_key.len(),
        idempotency_key.len()
    )
}

fn update_payload_sha256(
    scope: &ResolvedPrefScope,
    subject_id: &str,
    locale: &str,
    reduced_motion: bool,
    expected_version: u64,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(PREF_UPDATE_DIGEST_DOMAIN);
    hasher.update(scope.scope_kind.as_bytes());
    hasher.update(b"\0");
    hasher.update(scope.scope_owner.as_bytes());
    hasher.update(b"\0");
    hasher.update(subject_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(locale.as_bytes());
    hasher.update(b"\0");
    hasher.update(if reduced_motion { b"1" } else { b"0" });
    hasher.update(b"\0");
    hasher.update(expected_version.to_le_bytes());
    encode_hex(&hasher.finalize())
}

fn result_json(locale: &str, reduced_motion: bool, version: u64) -> Value {
    json!({
        "locale": locale,
        "reduced_motion": reduced_motion,
        "version": version,
    })
}

/// Strictly validates `CR-02.preferences.read.v1.schema.json` and reads durable
/// preferences for `(scope, server_authenticated_subject_id)`.
/// When no row exists yet, creates ZERO rows and returns `{ locale: default_or_ru, reduced_motion: false, version: 1 }`.
pub fn handle_preferences_read(
    state: &PreferencesState,
    subject_id: &str,
    req_val: &Value,
    default_community_locale: Option<&str>,
) -> Result<Value, PrefError> {
    validate_subject_id(subject_id)?;
    let Some(root) = req_val.as_object() else {
        return Err(PrefError::invalid_request("request", "TYPE"));
    };
    for key in root.keys() {
        if !matches!(
            key.as_str(),
            "request_id" | "scope" | "input" | "security_references"
        ) {
            return Err(PrefError::invalid_request(key, "UNKNOWN_FIELD"));
        }
    }

    let _request_id = validate_opaque_str(root.get("request_id"), "request_id")?;
    let scope = parse_and_resolve_scope(root.get("scope"), subject_id)?;

    let Some(input_val) = root.get("input") else {
        return Err(PrefError::invalid_request("input", "REQUIRED"));
    };
    let Some(input_obj) = input_val.as_object() else {
        return Err(PrefError::invalid_request("input", "TYPE"));
    };
    if let Some(unknown_key) = input_obj.keys().next() {
        return Err(PrefError::invalid_request(
            &format!("input.{unknown_key}"),
            "UNKNOWN_FIELD",
        ));
    }

    if let Some(sec_refs) = root.get("security_references") {
        validate_security_references(sec_refs)?;
    }

    if let Some(rec) = state.records.get(&scope.record_key) {
        Ok(result_json(&rec.locale, rec.reduced_motion, rec.version))
    } else {
        let fallback = normalize_fallback_locale(default_community_locale);
        Ok(result_json(fallback, false, 1))
    }
}

/// Strictly validates `CR-02.preferences.update.v1.schema.json` and executes durable
/// preference create/update with idempotency and optimistic concurrency (`expected_version`).
/// Returns `(result_json, mutated)` where `mutated == false` on same-key idempotent replay.
pub fn handle_preferences_update(
    state: &mut PreferencesState,
    subject_id: &str,
    req_val: &Value,
    now_secs: i64,
) -> Result<(Value, bool), PrefError> {
    validate_subject_id(subject_id)?;
    let Some(root) = req_val.as_object() else {
        return Err(PrefError::invalid_request("request", "TYPE"));
    };
    for key in root.keys() {
        if !matches!(
            key.as_str(),
            "request_id"
                | "scope"
                | "input"
                | "idempotency_key"
                | "expected_version"
                | "security_references"
        ) {
            return Err(PrefError::invalid_request(key, "UNKNOWN_FIELD"));
        }
    }

    let _request_id = validate_opaque_str(root.get("request_id"), "request_id")?;
    let scope = parse_and_resolve_scope(root.get("scope"), subject_id)?;
    let idempotency_key = validate_opaque_str(root.get("idempotency_key"), "idempotency_key")?;

    let expected_version = match root.get("expected_version") {
        None => return Err(PrefError::invalid_request("expected_version", "REQUIRED")),
        Some(v) => match v.as_u64() {
            Some(n) if n >= 1 => n,
            Some(_) => return Err(PrefError::invalid_request("expected_version", "RANGE")),
            None => {
                if v.is_i64() {
                    return Err(PrefError::invalid_request("expected_version", "RANGE"));
                }
                return Err(PrefError::invalid_request("expected_version", "TYPE"));
            }
        },
    };

    let Some(input_val) = root.get("input") else {
        return Err(PrefError::invalid_request("input", "REQUIRED"));
    };
    let Some(input_obj) = input_val.as_object() else {
        return Err(PrefError::invalid_request("input", "TYPE"));
    };
    for key in input_obj.keys() {
        if !matches!(key.as_str(), "locale" | "reduced_motion") {
            return Err(PrefError::invalid_request(
                &format!("input.{key}"),
                "UNKNOWN_FIELD",
            ));
        }
    }

    let locale = match input_obj.get("locale") {
        None => return Err(PrefError::invalid_request("input.locale", "REQUIRED")),
        Some(v) => match v.as_str() {
            Some("ru") => "ru",
            Some("en") => "en",
            Some(_) => return Err(PrefError::invalid_request("input.locale", "FORMAT")),
            None => return Err(PrefError::invalid_request("input.locale", "TYPE")),
        },
    };

    let reduced_motion = match input_obj.get("reduced_motion") {
        None => return Err(PrefError::invalid_request("input.reduced_motion", "REQUIRED")),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| PrefError::invalid_request("input.reduced_motion", "TYPE"))?,
    };

    if let Some(sec_refs) = root.get("security_references") {
        validate_security_references(sec_refs)?;
    }

    let payload_sha256 =
        update_payload_sha256(&scope, subject_id, locale, reduced_motion, expected_version);
    let idem_key = idempotency_composite_key(&scope.record_key, idempotency_key);

    if let Some(stored) = state.idempotency.get(&idem_key) {
        if stored.payload_sha256 == payload_sha256 {
            return Ok((
                result_json(&stored.locale, stored.reduced_motion, stored.version),
                false,
            ));
        }
        return Err(PrefError::idempotency_conflict());
    }

    let next_version = match state.records.get(&scope.record_key) {
        None => {
            if expected_version != 1 {
                return Err(PrefError::version_conflict());
            }
            1
        }
        Some(existing) => {
            if expected_version != existing.version {
                return Err(PrefError::version_conflict());
            }
            existing
                .version
                .checked_add(1)
                .ok_or_else(PrefError::version_conflict)?
        }
    };

    state.records.insert(
        scope.record_key.clone(),
        PreferenceRecord {
            scope_kind: scope.scope_kind,
            scope_owner: scope.scope_owner,
            subject_id: subject_id.to_owned(),
            locale: locale.to_owned(),
            reduced_motion,
            version: next_version,
            updated_at_secs: now_secs,
        },
    );

    state.idempotency.insert(
        idem_key,
        StoredPrefIdempotency {
            payload_sha256,
            locale: locale.to_owned(),
            reduced_motion,
            version: next_version,
            recorded_at_secs: now_secs,
        },
    );

    Ok((result_json(locale, reduced_motion, next_version), true))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_req(scope: Value) -> Value {
        json!({
            "request_id": "req-read-1",
            "scope": scope,
            "input": {}
        })
    }

    fn update_req(
        scope: Value,
        locale: &str,
        reduced_motion: bool,
        expected_version: u64,
        idempotency_key: &str,
    ) -> Value {
        json!({
            "request_id": format!("req-{idempotency_key}"),
            "scope": scope,
            "input": {
                "locale": locale,
                "reduced_motion": reduced_motion
            },
            "idempotency_key": idempotency_key,
            "expected_version": expected_version
        })
    }

    #[test]
    fn absent_row_read_returns_fallback_without_creating_row() {
        let state = PreferencesState::default();
        let tenant_scope = json!({ "kind": "TENANT", "tenant_id": "tenant-alpha" });

        let res_ru = handle_preferences_read(&state, "subj-1", &read_req(tenant_scope.clone()), None)
            .expect("read absent with default ru");
        assert_eq!(
            res_ru,
            json!({ "locale": "ru", "reduced_motion": false, "version": 1 })
        );

        let res_en =
            handle_preferences_read(&state, "subj-1", &read_req(tenant_scope), Some("en"))
                .expect("read absent with community default en");
        assert_eq!(
            res_en,
            json!({ "locale": "en", "reduced_motion": false, "version": 1 })
        );
        assert!(state.records.is_empty());
        assert!(state.idempotency.is_empty());
    }

    #[test]
    fn first_save_creates_version_1_and_subsequent_save_increments_with_cas_and_idempotency() {
        let mut state = PreferencesState::default();
        let scope = json!({ "kind": "TENANT", "tenant_id": "tenant-alpha" });
        let now = 1_765_000_000_i64;

        // Absent row with expected_version != 1 must fail VERSION_CONFLICT (409).
        let bad_first = handle_preferences_update(
            &mut state,
            "subj-1",
            &update_req(scope.clone(), "en", false, 2, "idem-bad-first"),
            now,
        )
        .expect_err("absent row with expected_version 2 must fail");
        assert_eq!(bad_first.status, 409);
        assert_eq!(bad_first.code, "VERSION_CONFLICT");
        assert!(state.records.is_empty());

        // First save with expected_version == 1 creates persisted version == 1.
        let (first_val, first_mutated) = handle_preferences_update(
            &mut state,
            "subj-1",
            &update_req(scope.clone(), "en", false, 1, "idem-1"),
            now + 1,
        )
        .expect("first save creates version 1");
        assert!(first_mutated);
        assert_eq!(
            first_val,
            json!({ "locale": "en", "reduced_motion": false, "version": 1 })
        );
        assert_eq!(state.records.len(), 1);
        assert_eq!(state.records["TENANT:tenant-alpha:subj-1"].version, 1);

        // Same-key same-payload replay returns original result without mutating or bumping version.
        let (replay_val, replay_mutated) = handle_preferences_update(
            &mut state,
            "subj-1",
            &update_req(scope.clone(), "en", false, 1, "idem-1"),
            now + 2,
        )
        .expect("same-key replay succeeds");
        assert!(!replay_mutated);
        assert_eq!(replay_val, first_val);
        assert_eq!(state.records["TENANT:tenant-alpha:subj-1"].version, 1);

        // Same-key different-payload must fail IDEMPOTENCY_CONFLICT (409).
        let idem_err = handle_preferences_update(
            &mut state,
            "subj-1",
            &update_req(scope.clone(), "ru", false, 1, "idem-1"),
            now + 3,
        )
        .expect_err("changed payload with reused key must fail");
        assert_eq!(idem_err.status, 409);
        assert_eq!(idem_err.code, "IDEMPOTENCY_CONFLICT");

        // Second save (reduced_motion=true) with expected_version == 1 increments to version == 2.
        let (second_val, second_mutated) = handle_preferences_update(
            &mut state,
            "subj-1",
            &update_req(scope.clone(), "en", true, 1, "idem-2"),
            now + 4,
        )
        .expect("second save increments to version 2");
        assert!(second_mutated);
        assert_eq!(
            second_val,
            json!({ "locale": "en", "reduced_motion": true, "version": 2 })
        );

        // Readback confirms persisted version == 2.
        let read_after =
            handle_preferences_read(&state, "subj-1", &read_req(scope.clone()), Some("ru"))
                .expect("read persisted");
        assert_eq!(read_after, second_val);

        // Stale expected_version == 1 with new idempotency_key fails VERSION_CONFLICT (409).
        let stale_err = handle_preferences_update(
            &mut state,
            "subj-1",
            &update_req(scope, "ru", false, 1, "idem-stale"),
            now + 5,
        )
        .expect_err("stale expected_version must fail");
        assert_eq!(stale_err.status, 409);
        assert_eq!(stale_err.code, "VERSION_CONFLICT");
    }

    #[test]
    fn global_owner_isolates_distinct_subjects_and_rejects_extra_schema_fields() {
        let mut state = PreferencesState::default();
        let global_scope = json!({ "kind": "GLOBAL_OWNER" });
        let now = 1_765_000_100_i64;

        let (s1, m1) = handle_preferences_update(
            &mut state,
            "subj-alice",
            &update_req(global_scope.clone(), "en", true, 1, "idem-a1"),
            now,
        )
        .expect("alice update");
        assert!(m1);
        assert_eq!(
            s1,
            json!({ "locale": "en", "reduced_motion": true, "version": 1 })
        );

        // Distinct subject Bob sees default fallback, never Alice's preferences.
        let bob_read =
            handle_preferences_read(&state, "subj-bob", &read_req(global_scope.clone()), None)
                .expect("bob read");
        assert_eq!(
            bob_read,
            json!({ "locale": "ru", "reduced_motion": false, "version": 1 })
        );

        let (s2, m2) = handle_preferences_update(
            &mut state,
            "subj-bob",
            &update_req(global_scope.clone(), "ru", false, 1, "idem-a1"),
            now + 1,
        )
        .expect("bob independent key & row");
        assert!(m2);
        assert_eq!(
            s2,
            json!({ "locale": "ru", "reduced_motion": false, "version": 1 })
        );
        assert_eq!(state.records.len(), 2);

        // Client attempting to smuggle UID inside GLOBAL_OWNER scope MUST be rejected.
        let spoof_scope = json!({
            "request_id": "req-spoof",
            "scope": { "kind": "GLOBAL_OWNER", "subject_id": "subj-alice" },
            "input": {}
        });
        let spoof_err =
            handle_preferences_read(&state, "subj-bob", &spoof_scope, None).expect_err("spoof");
        assert_eq!(spoof_err.status, 400);
        assert_eq!(spoof_err.code, "INVALID_REQUEST");

        // Wire locale must be strictly lowercase "ru" | "en" (never "RU" | "EN").
        let upper_locale = update_req(global_scope, "EN", false, 1, "idem-upper");
        let loc_err =
            handle_preferences_update(&mut state, "subj-bob", &upper_locale, now + 2)
                .expect_err("uppercase EN rejected");
        assert_eq!(loc_err.status, 400);
        assert_eq!(loc_err.code, "INVALID_REQUEST");
        assert_eq!(loc_err.field_errors[0].field, "input.locale");
        assert_eq!(loc_err.field_errors[0].reason, "FORMAT");

        // Error envelope conforms to closed schema shape.
        let env = loc_err.to_error_envelope("corr-123");
        assert_eq!(env["code"], "INVALID_REQUEST");
        assert_eq!(env["correlation_id"], "corr-123");
        assert_eq!(env["retryable"], false);
    }
}
