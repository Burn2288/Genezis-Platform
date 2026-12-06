# DEV-27 Canonical API Seams & Wire Contract Specification

All server interactions use the single canonical transport:
- `POST /v2/contracts/{childID}`
- Required header: `X-Contract-Manifest: 2`
- Standard request envelope: `{ request_id, scope: { tenant_id, community_id, resource_id? }, input, [idempotency_key, expected_version], security_references? }`
- Standard closed error envelope (`common.schema.json#/$defs/Error`): `{ code, correlation_id, retryable, field_errors? }` (plus safe detail metadata in synthetic diagnostics where permitted).

## 1. Authoritative Domain Boundaries (Modular `crates/runtime/src/core_ops/onboarding/`)

All persisted DEV-27 state lives in `MfaState::onboarding: OnboardingState` inside PostgreSQL `dev11_mfa.state`, mutated atomically under `mfa_store::lock_op -> write_op -> commit_mfa`.
Zero new independent writers for `ByobState`, `ProjectTeamState`, or `StepUpState`.

### Shared Role-Free Capability Matrix (Never Derived From Role Labels)
| Capability | Contracts | Assurance | Notes |
|---|---|---|---|
| `home.read` | `CR-03.home.read.v1`, `CR-01.settings.read.v1` | `SESSION` | Checked against live `OnboardingState` grants for `(subject_id, community_id)` |
| `settings.configure` | `CR-01.settings.update.v1` | **Fresh intent-bound `STEP_UP`** | Uses `CR-14.assurance.*` (`intent_command_id="CR-01.settings.update.v1"`, `intent_target_id=community_id` or `tenant_id`). Updating description NEVER changes permissions. |
| `form.draft` | `CR-04.form.draft.save.v1` | `SESSION` | Separate from `form.preview` & `form.publish`. Rejected on `PUBLISHED` versions. |
| `form.preview` | `CR-04.form.preview.v1` | `SESSION` | Read-only. Zero submission, current pointer, or outbox mutation. |
| `form.publish` | `CR-04.form.publish.v1` | **Fresh intent-bound `STEP_UP`** | Requires BOTH `onboarding` grant `form.publish` AND live `AuthorityState` `Action::FormPublish` via `authority::policy::current_grant`. Intent-bound to `(CR-04.form.publish.v1, form_id)`. |
| `form.configure` | `CR-04.form.versions.list.v1`, `CR-04.onboarding.projection.v1` (editor branch) | `SESSION` | Separate from `form.publish`. |
| `onboarding.self` | `CR-04.onboarding.start.v1`, `CR-04.onboarding.resume.v1` | `SESSION` | Scoped self-service start/resume on `PUBLISHED` community. |
| `submission.self` | `CR-04.form.read.v1`, `CR-04.onboarding.draft.save.v1`, `CR-05.source.submit.v1`, `CR-04.onboarding.projection.v1` (self branch) | `SESSION` | Ownership strictly enforced (`submission.subject_id == caller.subject_id`). |

## 2. Exact Frozen D2 Contracts (12 Canonical)

1. **`CR-03.home.read.v1`**
   - Input: `{ community_id }`
   - Output (`PUBLISHED` branch): `{ community_id, name, description, rules_version, onboarding: { state, submission_id, [initial_space_results] }, grant: { state, version }, observation, observed_at, actions, [permitted_actions], rules: { form_id, rules_version, rules_text, locale, locale_fallback }, publication_state: "PUBLISHED" }`
   - Output (`UNCONFIGURED` branch): `rules_version: null`, `rules: null`, `publication_state: "UNCONFIGURED"`, `actions` subset of `["UNAVAILABLE", "SUPPORT", "NONE"]`.
   - Note: `rules.rules_text` delivers the published community rules text directly on Community Home!

2. **`CR-01.settings.read.v1`** (`view: "SETTINGS"`)
   - Input: `{ community_id?, view?: "SETTINGS" }`
   - Output: `{ locale: "ru"|"en", timezone: "UTC", version, community: { community_id, version, description } | null, view: "SETTINGS" }`

3. **`CR-01.settings.update.v1`** (Fresh intent-bound `STEP_UP`)
   - Input branch A: `{ intent: "COMMUNITY_HOME", community_id, description }` (CAS `expected_version == community.version`)
   - Input branch B: `{ intent: "TENANT_PRESENTATION", locale: "ru"|"en" }` (CAS `expected_version == tenant_settings.version`)
   - Output: `{ locale, version }`

4. **`CR-04.form.draft.save.v1`**
   - Input: `{ community_id, write_mode: "CREATE"|"UPDATE", choices: [{ choice_id, label, kind: "KNOWN"|"OTHER"|"UNKNOWN", label_i18n?: { ru, en? } }], rules_text, rules_i18n?: { ru, en? } }` + `expected_version`
   - Output: `{ form_id, version, state: "DRAFT", write_mode }` (`version == 1` on `CREATE`; `version >= 2` on `UPDATE`)
   - **Normative Structured Encoding Compatible with Frozen D2 Schema (`additionalProperties: false`):**
     - Frozen `CR-04.form.draft.save.v1` / `preview` / `publish` / `read` schemas define `rules_text`, `rules_i18n: { ru, en? }`, and `choices[].{ choice_id, label, kind, label_i18n }`, without separate JSON keys for `heading`, `intro`, `question`.
     - To satisfy both Frozen D2 schema strictness (`additionalProperties: false`) AND DEV-27 §9's mandatory `Heading (1–100)` + `Intro (1–500)` + `Question (1–200)` + `Rules` fields per locale without inventing non-standard wire fields, the structured 4-paragraph plain-text representation inside `rules_i18n.{ru, en}` (and `rules_text`) uses `\n\n` delimiters:
       ```
       <Heading (1..100 Unicode scalars)>
       
       <Intro (1..500 Unicode scalars)>
       
       <Question (1..200 Unicode scalars)>
       
       <Rules body (>=1 Unicode scalar)>
       ```
     - Total normalized length <= 2048 Unicode scalars per locale (fitting schema `maxLength: 2048`).
     - Server (`S1::model` + `S3::form_draft`) performs pure-Rust NFC normalization, whitespace trimming, HTML/disallowed control-char rejection (`<`, `>`, control chars other than `\n`), validates all 4 segments + bounds per `ru` and `en`, validates `choices` (2..12 items, each label `ru` & `en` 1..100, unique normalized labels per locale, exact 1 `UNKNOWN`, exact 1 `OTHER`, non-empty unique `choice_id`), and enforces `CREATE` (`expected_version == 1` absent sentinel, no active draft) vs `UPDATE` (existing `DRAFT` CAS). Client (`apps/mini-app/src/api/onboarding.ts`) provides serialize/parse helpers so editors and applicant forms render 4 clean structured sections!

5. **`CR-04.form.preview.v1`**
   - Input: `{ form_id, form_version }`
   - Output: `{ form_id, version, rules_text, choices, locale, locale_fallback, rules_i18n }`
   - Strictly read-only.

6. **`CR-04.form.publish.v1`** (Fresh intent-bound `STEP_UP`)
   - Input: `{ community_id, form_id, choices, rules_text, rules_i18n? }` + `expected_version`
   - Output: `{ form_id, version }` (`version >= 2` published immutable revision)
   - RulesVersion mapping: publishing a draft whose `rules_body` (rules segment) changed creates a new `RulesVersionRecord` (`rules_version = old + 1`); if the rules body is unchanged, `rules_version` stays at the current published `rules_version`.
   - Policy replacement behavior: if `community.mandatory_rules_replacement` is enabled (or requested by published policy fixture when rules text materially changed and a new rules revision explicitly replaces prior policy), existing `IN_PROGRESS` submissions bound to an older `rules_version` transition to `EXPIRED` with `expiry_reason = "POLICY_REPLACED"`. Otherwise, normal new version publication preserves active `IN_PROGRESS` attempts on their frozen `(form_id, form_version, rules_version)`. Already-`SUBMITTED` attempts are NEVER expired.

7. **`CR-04.form.versions.list.v1`**
   - Input: `{ form_id, after_version?, limit? }`
   - Output: `{ form_id, versions: [{ version, state: "DRAFT"|"PUBLISHED"|"RETIRED", published_at }], next_after_version }`

8. **`CR-04.form.read.v1`**
   - Input: `{ submission_id }`
   - Output: `{ form_id, version, rules_text, choices: [{ choice_id, label, kind }], locale, locale_fallback }` (specifically reads the FROZEN `FormVersion` bound to `submission_id`!).

9. **`CR-04.onboarding.start.v1`**
   - Input: `{ community_id }` + `expected_version` (`1` sentinel on new attempt) + `idempotency_key`
   - Output: `{ submission_id, form_version, version, state: "IN_PROGRESS", next_action, initial_space_policy_id, initial_space_policy_revision, last_activity_at, expires_at }`
   - Also creates `AttributionTouchRecord` atomically in the same commit (`observed_invite` / `campaign_id` set ONLY from declared synthetic entry observation fixture, or `None` -> `UNKNOWN`).
   - Limitation explicitly documented per §11: `REUSED_FORM` branch requires an external admission/reentry producer from DEV-28+ and is not synthetically fabricated.

10. **`CR-04.onboarding.resume.v1`**
    - Input: `{ community_id }` + `expected_version` + `idempotency_key`
    - Output: `{ submission_id, form_version, version, state: "IN_PROGRESS"|"SUBMITTED"|"EXPIRED", next_action, initial_space_policy_id, initial_space_policy_revision, last_activity_at, expires_at }`
    - NEVER increments `version`, NEVER creates a new `entry_generation`, NEVER extends `expires_at`.

11. **`CR-04.onboarding.draft.save.v1`**
    - Input: `{ submission_id, form_version, answer?: { choice_id, other_text? }, accepted_rules }` + `expected_version` + `idempotency_key`
    - Output: `{ submission_id, version, state: "IN_PROGRESS", last_activity_at, expires_at }` (`expires_at = last_activity_at + 7d`)
    - `other_text`: normalized NFC+trim, empty -> absent (`None`), 1–120 Unicode scalars on `OTHER` only; **forbidden** (`INVALID_REQUEST`) when selected choice is `KNOWN` or `UNKNOWN`.

12. **`CR-05.source.submit.v1`** (Protocol `INT-ONB-SOURCE-SUBMIT-v1`)
    - Input: `{ submission_id, form_version, answer: { choice_id, other_text? }, rules_version, accepted_rules: true }` + `expected_version` + `idempotency_key`
    - Output: `{ submission_id, version, state: "SUBMITTED" }`
    - Atomic PostgreSQL commit: updates `OnboardingSubmission` (`SUBMITTED`, `submitted_at`, `rules_accepted_at`), copies exact typed `SourceAnswer` into `AttributionTouch.self_report` WITHOUT touching `observed_invite`/`campaign_id`/`observed_at`, writes `CommitReceipt` + idempotency + audit + event records.

## 3. Declared Read-Only UI Projection (`CR-04.onboarding.projection.v1`)
- Strictly read-only (`SESSION`, zero domain/pointer/expiry/attribution mutation).
- Bridges two Frozen D2 schema read gaps without altering Frozen `CR-*.schema.json`:
  - **Applicant / Owner Self Read (`submission_id` or `community_id`):** returns caller's own saved `answer` (`choice_id`, `other_text`), `accepted_rules`, `rules_version`, `expiry_reason`, `submitted_at`, and sanitized `attribution` summary (`observed_kind`, `observed_synthetic`, `observed_invite`, `campaign_id`, `self_report`, `evidence_quality`), plus `grant_state="NONE"`, `decision_state="PENDING_DEV28"`, `membership_observation="UNKNOWN"`, `operation_state="NONE"`.
  - **Form Editor Read (`community_id`):** returns `active_form_id`, `active_draft_version`, `current_published_version`, `current_rules_version`, `mandatory_rules_replacement`, `community_version`, and live role-free capability flags (`can_configure_settings`, `can_draft`, `can_preview`, `can_publish`, `can_list_versions`, `can_start_onboarding`, `can_submit`) evaluated from `OnboardingState` + `AuthorityState`.
