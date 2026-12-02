# D2 independent subject review · auth, privacy, RuleSpec

Subject: `3564b6bc4273e6098aec05bdac487e7b91ca189b`; local snapshot `d2-audit-subject/docs/d2/v1/`. This is a component of the chief auditor's review, not a second independent full-project acceptance. No product/runtime/live checks were performed. No subject file was modified.

## Findings

### AR-01 · P1 · Accepted anti-flood behavior has no executable documentary path

**Source obligation:** `FEATURE_CATALOG.csv:31`, `FC-MOD-ANTI-FLOOD`, scope and normative status ACCEPTED, requires bounded state, dedup and configurable thresholds. `01_MANIFEST.md:50` preserves U-06. `decisions/DESIGN_CANDIDATE.md:12` gives the concrete candidate: review after more than five observed messages in ten seconds for one subject/resource; notification at most once per subject/Community/day. `15_ACCEPTANCE.md:76` A-42 requires boundary and duplicate-delivery cases.

**Missing link:** `13_RULESPEC.md:9` and `schemas/rules.schema.json#/$defs/predicate` allow only `event.type`, `event.text`, `event.contentType`, `subject.isNewcomer`, with static `eq/contains/in/regex` and boolean composition. There is no history/count/time-window input or comparison, nor a normative internal detector producing a typed threshold fact. Search of all 388 files finds the anti-flood promise and acceptance criteria but no corresponding storage/producer/window algorithm. `quota_counter` is tenant/feature/window entitlement accounting (DDL §09 and `IP-quota-counter.write.v1`), without subject/resource key or message dedup; it is not a defined substitute.

**Counterexample:** a first message and a sixth message in the same ten-second interval have the same text/type/contentType/newcomer attributes. Every currently expressible predicate returns the same answer for both. The required threshold behavior depends on history that no specified evaluator input/producer supplies. An implementer must invent the missing subsystem, even if the recommended threshold is accepted unchanged.

**Correction:** specify the bounded observation window/dedup state and exact producer ownership, keys, window clock/boundaries, ordering/late delivery, expiry/restart, overflow and exceptions; expose a typed threshold fact/operator to RuleSpec or an explicitly defined internal detector using the same authorized intent path. Include the notification suppression state. Keep the scope and threshold recommendations governed by the delegated decision process.

**Documentary acceptance:** field → producer → rule → review/action → UX trace with inputs below, at and above threshold; duplicate same event, distinct identical messages, simultaneous arrivals, cross-subject/resource isolation, boundary time, restart and stale events. No product runtime is necessary to expose the intended outcomes in D2.

### AR-02 · P1 · Auth transition states contradict their storage/read contracts

1. `STATE_TRANSITIONS.csv:30` ST-029 transitions `StepUpProof` from ACTIVE|BOUND to **INVALID**. `schemas/step_up_proof.entity.schema.json:90` (`/properties/state`) permits only ACTIVE, BOUND, EXPIRED, REVOKED. `12_AUTH_PRIVACY.md:132` explicitly calls that a closed enum. Thus applying the canonical invalidation transition produces a schema-invalid authoritative record.
2. `STATE_TRANSITIONS.csv:79` ST-078 moves `FactorEnrollment` PENDING → **COMPLETED**. `08_CONTRACTS.md:215` says enrollment CAS → **VERIFIED**. `schemas/CR-14.assurance.read.v1.schema.json#/$defs/result/properties/result/allOf/5` permits ENROLLMENT states only PENDING, VERIFIED, EXPIRED, REVOKED. The completed enrollment from the transition table cannot be returned through its prescribed status read.

`10_DELIVERY_STATES.md` treats the CSV as the authorized transition set; no INVALID→EXPIRED/REVOKED or COMPLETED→VERIFIED projection rule was found. These are not historical shortened endpoint aliases.

**Reproduction:** `d2-auth-state-counterexamples.json` records JSON Schema checks. `INVALID` fails proof state; EXPIRED/REVOKED pass. Full synthetic enrollment status result with COMPLETED fails; otherwise identical VERIFIED passes. The tests are documentation-schema checks, not product tests.

**Correction:** choose canonical persisted/visible states, split expiry/revocation transitions as needed, specify any intentional projection explicitly, and synchronize storage, transitions, status DTO, events and fixtures. Extend the consistency checker across all transitions and per-record status variants; the current seven public post-state assertions did not cover these paths.

### AR-03 · P1 · First-factor enrollment/bootstrap remains an unclosed contract

`COMMAND_CATALOG.json:12246` for `CR-14.assurance.factor.enrollment.begin.v1` requires `assurance=STEP_UP`; its allowed-state text names approved recovery as the substitution. `CAPABILITY_MATRIX.csv:115` explicitly requires a proof for the protected intent. `12_AUTH_PRIVACY.md:96` proposes a supervised, signed initial-owner invitation and independent control review; §128 and DESIGN_CANDIDATE require two verified persons and enrollment. No typed bootstrap admission contract or declared first-factor exception connects that invitation to enrollment.

**Counterexample:** a newly verified Telegram identity has no enrolled factor, has the prescribed nomination/invitation and independent project-control review, and tries to register its first passkey. The ordinary enrollment begin requires a StepUpProof; assurance.establish requires an already verified factor response. The described replacement is recovery, not first enrollment. Importing an external pre-enrolled credential or issuing a narrowly scoped bootstrap permit could solve this, but either is an additional unrecorded design decision. Do not solve it by silently weakening mandatory strong authentication.

**Persistence gap in the same flow:** the begin contract returns `enrollment_id` and `challenge_ref`; completion consumes an enrollment CAS and returns `enrollment_version`; ST-077/078 define a separate FactorEnrollment automaton. Yet the full DATA_DICTIONARY/DDL/entity schemas have no enrollment aggregate or explicit mapping to another authoritative record. `auth_challenge` has the separate Challenge machine, and `factor_registration` models the completed credential. A documented mapping is sufficient; a new table is not inherently required. The implementer presently must choose one.

**Correction:** use the owner's new delegation to select and document the complete first-owner/first-factor path, authority and limited bootstrap permit (or explicit external provider flow), one-time/expiry rules and persistence mapping. Separate normal factor addition, first enrollment and recovery. Describe the two-reviewer recovery path and its intermediate durable evidence without inventing consent or bypass credentials.

**Acceptance:** complete trace from no local factor to first ACTIVE factor and admissible owner activation, with independent approval, duplicate invite, expired/revoked invite, wrong subject/audience, concurrent completion and restart. Every intermediate aggregate, identifier and version must map to a schema/store/procedure. Also show normal additional-factor and recovery paths remain bound to their own assurance.

## Checked candidates not promoted to findings

- Twelve `COMMAND_CATALOG.assurance` strings differ from CAPABILITY_MATRIX. This alone is **not** a defect: `evidence/stream-5/ASSURANCE_SEMANTIC_MAP.csv` explicitly requires conjunction of coarse labels and stronger normative predicates. For approve and system evaluation the stronger guards remain mandatory. Avoid reporting a session-only authorization bypass from string inequality.
- Old shortened S4 child IDs are explicitly semantic aliases resolved by COMMAND_CATALOG.aliases and final integration precedence. Endpoint-name differences alone are not findings.
- PROPOSED numeric/provider choices do not require waiting for the owner after the new delegation. Engineer must record actual recommended choices and update dependent contracts. Legal/personnel/real deployment facts cannot be invented by accepting a design option.
- Privacy ACK/global tenant consistency and local-only proof Operation binding are being reviewed by the data/protocol reviewer; not duplicated here.

## Positive findings and source parity

Read primary `s0-owner-alignment-v1/TENANCY_AND_AUTHORIZATION.md` and `IDENTITY_DELTA_CONTRACTS.md`, plus D1 v2 AUTH/HANDLE/RULE-BOUND and verified-source ledger. D2 preserves strong sensitive-action assurance, separate OP identity/phishing-resistant factor/case JIT, authoritative proof bindings, private optional profile, protected operational identity, globally atomic handle uniqueness, separate unpublish/release/delete, explicit audience, generations and restore-deny principles. RuleSpec has a closed operator/action grammar, bounded inputs, no arbitrary code/network, shared causal limits, atomic whole-plan reservation, kill switch and a quarantine policy for ambiguous causal observations. These are meaningful improvements over D1.

## Suggested progress stages (for root's weighted assessment)

- **DOC-07 Identity/auth/permissions: 0.75.** A substantial full candidate exists with schemas and explicit normative bindings. Remaining lifecycle/state/bootstrap contract defects prevent 0.90 or final acceptance.
- **DOC-10 Rules/evaluator: 0.50.** The language and budget principles are specific, but an accepted stateful moderation function is not representable, and the data reviewer independently found missing durable evaluator storage. This is a substantial completeness gap, not merely a numeric owner choice.

These stages assess documentary completeness, not implementation, elapsed effort or number of files. Chief auditor should merge findings by engineering workstream and avoid duplicating the same state/storage defect across reports.
