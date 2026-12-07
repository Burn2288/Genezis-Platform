# DEV-28 Stream 5 (S5) — Wave 2 Backend Delivery Report (`FC-ATTR-CORRECT`)

- **Branch:** `s5-dev28`
- **Base Commit:** `f869ebc085e8f7ebf899949ce88ede8c083466cf`
- **Governance Status:** `FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`

## Exclusive Owned Files (Wave 2)

1. `crates/runtime/src/core_ops/onboarding/source_correction.rs`
2. `docs/development/DEV-28/stream-5/REPORT.md`

## Summary of Implemented Handlers (`source_correction.rs`)

Preserved exact Wave 1 `pub(crate)` signatures (`handle_source_read`, `handle_submission_correct`, `handle_correction_read`):

1. **`handle_source_read` (`CR-05.source.read.v1`):**
   - Validates closed request (`request_id`, `scope` = `TENANT`, `input.submission_id`) and rejects `BOOTSTRAP_RESTRICTED` sessions.
   - Strictly enforces `OnboardingCapability::SourceAnswerRead` (`source.answer.read`): denies `analytics_only_admin`, `owner` without `SourceAnswerRead`, or any `source.aggregate.read`-only actor with `403 FORBIDDEN` (`CAPABILITY_REQUIRED`). Cross-subject access additionally requires `OnboardingCapability::SubmissionPrivacyAgent` (`403 FORBIDDEN` otherwise); cross-tenant access fails closed with `404 NOT_FOUND`.
   - Immediately rejects deleted / `DELETION_PENDING` submissions via `privacy_bridge::is_submission_hidden_by_privacy` -> `404 NOT_FOUND` (`SUBMISSION_DELETED`).
   - Resolves `observed_campaign_id` from linked `AttributionTouchRecord` / latest `touch_history` and classifies `quality` (`"OBSERVED" | "SELF_REPORTED" | "CONFLICT" | "UNKNOWN"`) via `campaign_mapping::classify_evidence_quality`.
   - Returns strictly closed Frozen D2 result `{ submission_id, form_version, answer, observed_campaign_id, quality }`.

2. **`handle_submission_correct` (`CR-13.submission.correct.v1`):**
   - Validates closed request (`request_id`, `scope`, `input: { submission_id, answer, reason_code? }`, `idempotency_key`, `expected_version >= 1`).
   - Authorizes strictly `SubmissionPrivacyAgent` OR (`sub.subject_id == ctx.subject_id && SubmissionSelf`), rejecting cross-tenant (`404 NOT_FOUND`) and unauthorized actors (`403 FORBIDDEN`).
   - Immediately rejects deleted / `DELETION_PENDING` submissions (`409 INVALID_STATE`, `SUBMISSION_DELETED`), non-`Submitted` attempts (`SUBMISSION_NOT_SUBMITTED`), and derived `REUSED_FORM` receipts (`REUSED_FORM_NOT_CORRECTABLE_DIRECTLY`), checks idempotency (`check_idempotency`), and enforces CAS (`req.expected_version == sub.version`, else `409 VERSION_CONFLICT`).
   - Validates `answer` strictly against the **frozen** `(sub.form_id, sub.form_version)` `FormVersionRecord` (rejecting choices from newer form versions, requiring `1..=120` Unicode scalars on `OTHER`, rejecting non-empty `other_text` on `KNOWN`/`UNKNOWN`).
   - Syncs `PrivacyState` via `privacy_bridge::sync_submission_to_privacy`, records DEV-22 sealed 5-lane watermark & `CorrectionJob` via `privacy::correction::record_onboarding_privacy_action(..., CorrectionActionKind::Correct, ...)`, updates `sub.answer` & `sub.version = expected_version + 1`, updates `AttributionTouchRecord.self_report` and `last_touch.self_report` WITHOUT modifying `observed_invite`, `campaign_id`, `campaign_revision`, `first_touch`, `entry_generation`, grants, or membership.
   - Persists `CorrectionHistoryRecord` in `onboarding.correction_records`, updates `submission_ext.{correction_count, last_corrected_at_secs, last_correction_id}`, bumps `onboarding.analytics_watermark_epoch` (`"CORRECTION_APPLIED"`), records `CommitReceipt`, `AuditEvent`, `EventRecord`, and idempotency ledger, and returns closed Frozen D2 `{ submission_id, version, state: "CORRECTED", correction_id }`.

3. **`handle_correction_read` (`CR-13.correction.read.v1`):**
   - Validates closed `{ correction_id }`, enforces tenant isolation (`404 NOT_FOUND`) and caller authority (`SubmissionPrivacyAgent` or own `SubmissionSelf`/`HomeRead`).
   - Reads `PrivacyState::correction_jobs`, `watermarks`, and `restore_barrier.applied_watermark_ids` to return honest `"APPLYING"` with `remaining_projections: ["restore_barrier"]` until confirmed, transitioning to `"CONFIRMED"` / `[]` once confirmed.
   - Strictly excludes any removed or corrected answer text from output.

4. **Unit Tests (`#[cfg(test)] mod tests`):**
   - Verify capability split (`analytics_only_admin` & `owner` denied `403`, cross-subject `applicant_2` denied `403`, foreign tenant `404`, self & `privacy_agent` succeed), post-delete read & correction denial, frozen `FormVersion` choice enforcement against newer v2 forms, `OTHER` empty and `>120` Unicode scalar rejection vs exact `120` scalar success, CAS `409 VERSION_CONFLICT`, `version = expected_version + 1`, preserved `observed_invite`/`campaign_id`/`first_touch`, analytics watermark epoch bump, and `APPLYING` (`["restore_barrier"]`) -> `CONFIRMED` (`[]`) restore barrier transition with zero answer text leakage.

## Static Verification
- Verified LF-only (`0` CR), `0` tabs, trailing LF across both Wave 2 S5 files.
- Verified `0` Rust 1.88 let-chains (`if let ... &&` / `&& let`), `0` ambient `chrono::Utc::now()`/`Local::now()`, balanced delimiters, and exact signature & import symbol alignment against `f869ebc085e8f7ebf899949ce88ede8c083466cf`.
- Verified `git diff --name-only f869ebc085e8f7ebf899949ce88ede8c083466cf` lists strictly ONLY the 2 Wave 2 S5 files.
- Note: Full `cargo test --locked -p genezis-runtime` executes on the `ubuntu-24.04` Linux CI runner (`cargo` is not installed on this Windows worktree host).
