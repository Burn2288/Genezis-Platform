# DEV-34 Authoritative API Seams, Frozen D2 Contracts & UI Contracts

All contracts execute via `POST /v2/contracts/{child_id}` inside a single PostgreSQL `MfaStore` UOW (`BROWSER_COOKIE` or functional cookie). Mutating contracts enforce Origin/CSRF checks, `BOOTSTRAP_RESTRICTED -> 403`, `idempotency_key`, and `expected_version >= 1`.

## 1. Frozen D2 Contracts (`CR-09.rule.*.v1`)
1. `CR-09.rule.list.v1` (`rule.read`, read-only session):
   - `input`: `{ page: { limit: number, cursor?: string | null } }`
   - `result`: `{ items: [{ rule_id: string, version: number, state: "DRAFT"|"PUBLISHED"|"DISABLED" }], next_cursor: string | null }` (exact Frozen D2 2 keys).
2. `CR-09.rule.draft.save.v1` (`rule.draft`, mutation, `SESSION`, `idempotency_key`, `expected_version >= 1`):
   - `input`: `{ rule_id: string, rule_version: number (>=1), rule: RuleSpec, write_mode: "CREATE"|"UPDATE" }`
   - `CREATE` requires `expected_version == 1` & rule absent (`409` if exists or `expected_version != 1`). `UPDATE` requires rule exists & `expected_version == rule.current_version` (`409 VERSION_CONFLICT` on mismatch).
   - Validates `RuleSpec` via `crate::rules::syntax::parse_rule` + `crate::rules::evaluator::validate_compilation` (`limitsVersion === 2`, valid trigger/predicate/regex/actions -> `400 INVALID_RULE_SPEC` on invalid regex/schema).
   - `result`: `{ rule_id, version, state: "DRAFT", evaluation: "NOT_EVALUATED" }` (exact Frozen D2 4 keys).
3. `CR-09.rule.preview.v1` (`rule.preview`, read-only session — NEVER mutates DB, quota, or outbox!):
   - `input`: `{ rule_id: string, rule_version: number (>=1), sample_event_ids: string[] (<= 20) }`
   - Evaluates the exact requested `rule_version` snapshot against resolved `RuleSampleEvent`s in `tenant_id` / `rule.resource_id`.
   - Note: returns `"NOT_EVALUATED"` if `sample_event_ids` is empty or event absent / rule disabled; `"MATCH"` if any matching sample event triggers rule predicate & `rule.enabled == true`; `"NO_MATCH"` if evaluated with zero matches; `"STOPPED"` if AST/regex/step budget exceeded.
   - `result`: `{ rule_id, version, state, evaluation: "NOT_EVALUATED"|"MATCH"|"NO_MATCH"|"STOPPED" }` (exact Frozen D2 4 keys).
4. `CR-09.rule.publish.v1` (`rule.publish`, Step-Up required via `security_references.proof_id` & `consume_step_up_proof_shared`, `idempotency_key`, `expected_version >= 1`):
   - Note: when `req.input` has NO `"rule_id"` key (empty `{}` preflight from DEV-25/26 AdminHome), `browser_session.rs` falls back to `handle_guarded_preflight("CR-09.rule.publish.v1", ...)`!
   - `input`: `{ rule_id: string, rule_version: number (>=1) }`
   - Requires `expected_version == rule.current_version` (`409`) and `rule_version == latest DRAFT version` (`409` if stale). Appends new immutable `PUBLISHED` snapshot (`new_version = current_version + 1 >= 2`).
   - `result`: `{ rule_id, version, state: "PUBLISHED", evaluation: "NOT_EVALUATED" }` (exact Frozen D2 4 keys).
5. `CR-09.rule.rollback.v1` (`rule.rollback`, Step-Up required, `idempotency_key`, `expected_version >= 1`):
   - `input`: `{ rule_id: string, rule_version: number (>=1) }` (historical `PUBLISHED` target version strictly `< current_version` or prior historical snapshot).
   - Preserves full immutable version history and appends a new monotonic forward `PUBLISHED` version (`new_version = current_version + 1 >= 2`) copying target snapshot's `RuleSpec` + setting `rolled_back_from_version = Some(input.rule_version)`.
   - `result`: `{ rule_id, version, state: "PUBLISHED", evaluation: "NOT_EVALUATED" }` (exact Frozen D2 4 keys).
6. `CR-09.rule.disable.v1` (`rule.disable`, Step-Up required, `idempotency_key`, `expected_version >= 1`):
   - `input`: `{ rule_id: string, rule_version: number (>=1) }`
   - Appends new monotonic `DISABLED` version (`new_version = current_version + 1 >= 2`).
   - `result`: `{ rule_id, version, state: "DISABLED", evaluation: "NOT_EVALUATED" }` (exact Frozen D2 4 keys).

## 2. Functional Testbed Workspace Projection
7. `CR-09.rule.projection.v1` (`rule.read`, read-only session):
   - `input`: `{ resource_id?: string, rule_id?: string }`
   - `result`: `{ tenant_id, community_id, resource_id, state_version, resources: [{ resource_id, name, resource_type }], rules: RuleDetailWire[], sample_events: RuleSampleEventWire[], durable_quota_used: number, effects_emitted_count: number, audit_log: RuleAuditWire[], permitted_actions: string[] }`.
   - `RuleDetailWire`: `{ rule_id, resource_id, current_version, latest_state, published_version: number | null, versions: RuleVersionWire[] }`.
   - `RuleVersionWire`: `{ rule_id, version, state, saved_at, updated_by, rolled_back_from_version: number | null, spec: RuleSpec }`.

## 3. Role-Free Capability Matrix (`RuleEditorCapability`)
- `proj-alpha`:
  - `subj-dev25-owner`, `subj-dev25-owner-diag`, `subj-dev25-admin` -> `rule.read`, `rule.draft`, `rule.preview`, `rule.publish`, `rule.rollback`, `rule.disable`.
  - `subj-dev25-mod` -> `rule.read`, `rule.preview` ONLY (`403` on draft/publish/rollback/disable).
  - `subj-dev25-member` -> NONE (`403 FORBIDDEN`).
  - `subj-dev25-applicant`, `subj-dev25-applicant-2` -> NONE (no membership -> `404 TENANT_NOT_VISIBLE`).
- `proj-beta`: `subj-dev25-foreign` -> all 6 caps on `proj-beta` ONLY (`404 NOT_FOUND` on `proj-alpha`).
- `Status::Revoked` in `AuthorityState` -> `403 FORBIDDEN`.

## 4. Seeded Synthetic Rules & Sample Events (ASCII English only)
- Rules on `res-alpha-1`:
  - `rule-alpha-links-v1` (current `v2 PUBLISHED`, `v1 DRAFT`): `trigger: "MESSAGE"`, `predicate: { op: "contains", field: "event.text", value: "http://" }`, `actions: [{ type: "warn" }]`, `limitsVersion: 2`, `priority: 50`.
  - `rule-alpha-spam-disable` (current `v2 PUBLISHED`, `v1 DRAFT`): `trigger: "MODERATION_FACT"`, `predicate: { op: "eq", field: "fact.kind", value: "SPAM_BURST" }`, `actions: [{ type: "review" }]`, `limitsVersion: 2`, `priority: 40`.
- Sample events on `res-alpha-1`:
  - `sample-msg-promo-link`: `trigger: "MESSAGE"`, `event_type: "MESSAGE"`, `event_text: "Check out http://spam.invalid promo now"`, `is_newcomer: true`, `is_bot: false`.
  - `sample-msg-clean-chat`: `trigger: "MESSAGE"`, `event_type: "MESSAGE"`, `event_text: "Hello community welcome to the discussion"`, `is_newcomer: false`, `is_bot: false`.
  - `sample-join-bot`: `trigger: "JOIN_OBSERVED"`, `event_type: "JOIN_OBSERVED"`, `is_newcomer: true`, `is_bot: true`.
  - `sample-fact-spam`: `trigger: "MODERATION_FACT"`, `event_type: "MODERATION_FACT"`, `fact_kind: "SPAM_BURST"`, `fact_count: 6`, `notification_eligible: true`.

## 5. TypeScript UI Prop & `data-testid` Contracts (S3 / S6 / S7)
- Route `{ kind: "rules" }` <-> `/app/rules`. Nav button `data-testid="nav-rules"` (RU `"Правила"` / EN `"Rules"`).
- `Moderation` stays untouched; `RulesView.tsx` MUST include `useEffect(() => { setFeedback(null); setError(null); }, [locale]);`.
- Single canonical state in `RulesView.tsx`: `editorMode: "SIMPLE" | "ADVANCED"`, `draftSpec: RuleSpec`, `advancedJsonText: string`, `advancedJsonError: string | null`.
  - Switching `SIMPLE -> ADVANCED`: formats `draftSpec` cleanly into `advancedJsonText`.
  - Switching `ADVANCED -> SIMPLE`: parses `advancedJsonText` into `draftSpec` (keeping all nested/complex fields untouched in `draftSpec`! Simple editor shows a read-only preserved-advanced-predicate notice when predicate is complex `all`/`any`/`not`/`regex` instead of overwriting it!).
- Required `data-testid`s:
  - View: `rules-view`, `rules-select`, `editor-mode-simple-btn`, `editor-mode-advanced-btn`, `rule-draft-save-btn`, `rules-refresh-btn`, `rules-feedback`, `rules-error`, `rules-offline-banner`, `rules-forbidden-state`.
  - `RuleSimpleEditorPanel.tsx`: `rule-simple-editor-panel`, `simple-rule-id-input`, `simple-trigger-select`, `simple-enabled-checkbox`, `simple-priority-input`, `simple-predicate-op-select`, `simple-predicate-field-select`, `simple-predicate-value-input`, `simple-action-type-select`, `simple-restrict-seconds-input`, `simple-complex-preserved-banner`.
  - `RuleAdvancedEditorPanel.tsx`: `rule-advanced-editor-panel`, `advanced-json-textarea`, `advanced-format-btn`, `advanced-apply-json-btn`, `advanced-json-error`.
  - `RulePreviewAndHistoryPanel.tsx`: `rule-preview-panel`, `preview-sample-checkbox-<id>`, `rule-preview-run-btn`, `preview-result-badge`, `preview-side-effect-counters`, `rule-stepup-proof-btn`, `rule-publish-btn`, `rule-disable-btn`, `rule-history-row-<rule_id>-v<ver>`, `rule-rollback-btn-<rule_id>-v<ver>`, `rules-audit-log`.
