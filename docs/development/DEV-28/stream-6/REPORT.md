# DEV-28 Wave 2 Report — Stream 6 (`s6`): Privacy Deletion Bridge (`CR-13.submission.delete.v1`) & Submit Hook (`FC-ATTR-CORRECT`)

- **Branch:** `s6-dev28`
- **Base Commit:** `f869ebc085e8f7ebf899949ce88ede8c083466cf`
- **Level / Policy:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`

## Exclusive Owned Files

1. `crates/runtime/src/core_ops/onboarding/privacy_bridge.rs`
2. `crates/runtime/src/core_ops/onboarding/submit.rs`
3. `docs/development/DEV-28/stream-6/REPORT.md`

---

## 1. `privacy_bridge.rs` (`CR-13.submission.delete.v1`)

- **Preserved Exact `pub(crate)` Signatures:** `handle_submission_delete`, `sync_submission_to_privacy`, and `is_submission_hidden_by_privacy`.
- **Closed Schema Compliance (`CR-13.submission.delete.v1.schema.json`):**
  - Strictly validates closed request `{ request_id, scope, input: { submission_id, reason_code?, confirmation_ref? }, idempotency_key, expected_version, security_references? }` (`#[serde(deny_unknown_fields)]`).
  - Returns closed result `{ submission_id, version, state: "DELETION_PENDING", correction_id }`.
- **Authorization & Idempotency:**
  - Rejects `BOOTSTRAP_RESTRICTED`, denies cross-tenant probes with `404 NOT_FOUND`, and requires `OnboardingCapability::SubmissionPrivacyAgent` or owner-self with `OnboardingCapability::SubmissionSelf` (`403 FORBIDDEN` otherwise).
  - Checks idempotency (`CR-13.submission.delete.v1`) BEFORE CAS/already-deleted checks so authorized identical replays return the original receipt (`mutated = false`) without undeleting, while payload changes conflict (`409 IDEMPOTENCY_CONFLICT`).
  - Enforces CAS (`req.expected_version == sub.version` -> else `409 VERSION_CONFLICT`) and rejects already-deleted records (`409 INVALID_STATE` / `SUBMISSION_ALREADY_DELETED`).
- **DEV-22 5-Lane Sealed Watermark & Immediate Hiding:**
  - Calls `sync_submission_to_privacy` and delegates to `crate::privacy::correction::record_onboarding_privacy_action(..., CorrectionActionKind::Delete, ...)` + `watermark_id_for_correction` to seal all 5 canonical consumer lanes (`>=37d` retention), create a non-reidentifying `TombstoneMarker`, and leave `CorrectionJob` in `APPLYING` with `ConsumerLane::Restore` pending until `confirm_onboarding_restore_barrier` runs.
  - Immediately clears `OnboardingSubmissionRecord.answer`, bumps `sub.version = expected_version + 1`, clears `AttributionTouchRecord.self_report` and matching `touch_history[].self_report` (preserving structural `observed_invite`, `campaign_id`, `campaign_revision`, and `entry_generation`), marks `SubmissionExtRecord` (`DeletionPending`, `deleted_at_secs`, `last_correction_id`, `is_suppressed_excluded = true`), appends `CorrectionHistoryRecord` (`action_kind: "DELETE"`), bumps `analytics_watermark_epoch` (`"SUBMISSION_DELETED"`), and emits `CommitReceipt`, `AuditEvent` (`dev28.submission.delete.v1`), and `EventRecord`.
  - Operational identity, `AuthorityState` memberships, and independent capability grants remain strictly untouched.

## 2. `submit.rs` (`CR-05.source.submit.v1`)

- Preserved exact `pub fn handle_source_submit(&mut OnboardingState, &mut OnboardingContext<'_>, &Value)` signature so `mod.rs` remains untouched.
- Preserved 100% of DEV-27 C08 behavior and all existing DEV-27 unit tests.
- Added privacy deletion guard: immediately rejects submissions marked deleted (`onboarding.is_submission_deleted(&submission_id)` -> `404 NOT_FOUND` / `SUBMISSION_DELETED`).
- Added durable `AttributionTouchHistoryRecord` upsert into `onboarding.touch_history` for `(submission_id, entry_generation)` with `accepted_at_secs = ctx.now_secs`, `self_report = Some(validated_answer)`, and preserved observed provenance, plus `onboarding.bump_analytics_watermark(ctx.now_secs, "SUBMISSION_ACCEPTED")`.

## 3. Unit Tests & Static Verification

- Added unit tests in `privacy_bridge.rs` verifying 5-lane sealed watermark (`>=37d`), non-reidentifying tombstone, immediate `is_submission_hidden_by_privacy == true`, `APPLYING` + `ConsumerLane::Restore` -> `confirm_onboarding_restore_barrier` -> `CONFIRMED` + `Deleted`, idempotent replay, stale CAS `409 VERSION_CONFLICT`, duplicate delete `409 INVALID_STATE` without undeleting, `403`/`404` authorization boundaries, and intact operational grants/`AuthorityState`.
- Added unit test in `submit.rs` verifying `touch_history` creation, `SUBMISSION_ACCEPTED` watermark bump, and `404 SUBMISSION_DELETED` rejection.
- Static verification: LF-only (`0` CR), `0` tabs, zero Rust 1.88 let-chains, zero ambient `Utc::now()`/`Local::now()`, balanced delimiters across all 3 exclusive files (`cargo` unavailable on this Windows host; full compilation & test suite runs on Linux CI).
