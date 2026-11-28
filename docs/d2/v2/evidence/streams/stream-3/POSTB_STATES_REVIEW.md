# Post-B state/source review

This is documentary validation of current local v2 artifacts, not product runtime, SQL concurrency, cleanup, encryption, Telegram, backup deletion or successful restore execution. No global readiness claim is made.

## Exact assigned source slice

POSTB_ASSIGNMENTS_STATES.csv contains exactly original source rows[129:193], zero-based indices129…192:64 distinct FIELD IDs, from FIELD-176 through FIELD-1081, in original order.46 rows are FIXED_CURRENT_SOURCE;18 are EXISTING_SOURCE_SUBSTANTIATED. Each current_assignment is copied literally from the current typed writer and checked again by check_postb_state_protocols.py. Original generic labels were not automatically classified as defects: existing validated request paths and exact state-transition sources are substantiated. Changed rows now identify the actual lookup, formula, timestamp, epoch/generation or trusted adapter decision. The data editor applied central writer changes; this child did not edit09, INTERNAL_PROTOCOLS or schemas.

The deadline correction deliberately selects a fixed24-hour reminder admission horizon: deadline=onboarding_reminder.created_at+86400seconds. Initial next_due_at=created_at+3600seconds; advancing next_due_at cannot extend deadline. Current membership/entry_generation, unfinished onboarding, policy authority and a current DRAFT submission's actual draft_expires_at remain independent eligibility checks. There are no invented episode-expiry or policy-cutoff columns. This is an explicit bounded design selection under parent delegation.

Seven earlier illegal literal states remain absent from their exact writer assignments: enrollment ISSUED; consumer PENDING/APPLYING; plan COMMITTED; member WAITING_EXTERNAL; nomination NOMINATED/PROJECT_STAGED. Their current canonical machine states remain schema-valid; no enum was widened to accept the earlier errors. The added FIELD-1081 accounting scope already correctly assigns RESOURCE/TENANT, distinct from privacy GLOBAL_OWNER; its complete-record positive/negative controls remain accepted/rejected respectively.

RuleEvaluation prose and ST-198 now use actual stored READY/EVALUATING/PLANNED/STOPPED rather than borrowing reservation states or a CLAIMED alias. Restriction dimensions now map actual apply causes and RuleSpec restrict.dimension sendMessages to {send_messages:false}; unsupported MUTE/BAN/polls producers were removed. Expiry uses required staff input.until or first admission UTC plus the frozen selected RuleSpec restrict.durationSeconds1…2592000; retries do not extend it. Untimed onboarding remains NULL until explicit completion lift. Full-record and finite normalizer controls reject invented polls and out-of-range durations, and warn/review create no restriction.

## Custody retention and replay/restore

Own10, transition atomic sets and event delivery metadata now follow the selected root rule: candidate validity<=T0+300s; receipt expiry=min(publication+300s,intake expiry). Never-activated ciphertext purge is due by min(earlier terminal invalidation,intake expiry)+60s. The hard created_at+360s bound already includes the scan interval; no additional60s is added. Successfully ACTIVE credentials are excluded from candidate purge. Later ACTIVE→REVOKED sets expires_at=revoked_at and purge is due by revoked_at+60s, without retroactively applying the old creation deadline. Minimal nonsecret control tombstones>=37d, immutable backup residuals<=30d and external nonce/key metadata horizons remain distinct. Missing a live purge deadline is a breach, not permission to use expired material.

The Post-B vectors include complete TENANT/GLOBAL_OWNER consumer and idempotency records. Finite semantic-key interleavings demonstrate that different random storage IDs cannot admit two same-scope absent creates, the same digest replays, and changed digest conflicts. The key uses tagged scope,actor,trusted catalog command,contract_version,canonical nullable target and client key. Separate global owners and tenant scopes do not collide. A full closed child request rejects forged client command authority. These models explicitly represent the declared unique-key/CAS protocol; they are not SQL execution.

A complete GLOBAL_OWNER privacy completion request includes all five current store generations, including RESTORE, and a sealed manifest with full ACK records. Finite quorum controls reject missing RESTORE ACK/current registry entry, rebuilt generation, other owner and other target. ACK ID/watermark revision/target revision/required applied revision/manifest digest and scope all participate. Schema acceptance alone does not claim that a database evaluates this quorum correctly.

## Validation

- Full records:268 transition fixtures PASS;97 entity fixtures PASS; zero failed or blocked. Public request/result/error branches and full event instances remain linked to exact stored targets. The idempotency fixture contains an actual child command's serialized result.
-194 complete-entity negatives reject undeclared fields and impossible UTC dates;19 custody-event negatives reject secret payload fields. Local Registry resolution and an explicit UTC calendar FormatChecker are used.
-247 active transition state/event checks pass; one historical ST-117 alias remains non-executing.42 auth status positives and four negatives pass.
-44 retained Stage-B focused vectors pass.56 new POSTB_STATE_PROTOCOL_VECTORS cases pass, covering schema records and explicitly labeled finite key/CAS/quorum/time models, source-byte equality and exact64-row ownership.

Artifacts: POSTB_ASSIGNMENTS_STATES.csv, POSTB_STATE_PROTOCOL_VECTORS.json, FULL_STATE_RECORD_VALIDATION.json, STATE_SCHEMA_VALIDATION.json, and their local checkers. The complementary public/internal request/result fixtures and central193-row aggregation belong to the contracts/data/parent reviewers. Runtime and independent transaction enforcement remain NOT_RUN.
