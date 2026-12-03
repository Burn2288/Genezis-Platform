# DEV10 S5 — normative and qualification preparation

Status: PREPARATION_ONLY / DESIGNED_NOT_RUN. Personally executed by the existing S5; no agents/sessions/delegation. Only this file and API_PROPOSAL.json are published. No types/imports are agreed or implemented yet. Chief remains sole seam/ownership coordinator. The exact main DEV10 prompt branch was not yet fetchable when preparing; A–S letters below are an explicitly provisional working matrix, not an invented replacement for Chief's prompt. Preparation continues independently; this is not a package-wide blocker.

## Exact baseline and scope

H9 727ee179efd78ce10e06d18e231d5b44d88e395a / tree1847decaefc98e93c0f82366f4b040f78c38de99 is the actual parent. Preserve every H9 code/evidence entry; main e235 is NOT a reset base. Frozen D2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f remains byte-identical. DEV09 accepted candidate4c2/tree72208067 and D944f55577 provenance are historical preserved inputs. C2run47159649900 stays FAILED/PARTIAL; C3run47183520131 is readonly verification of retained C2 execution, not new product execution. DEV10 changes product inputs, therefore requires its own actual execution after seams/integration. No readonly substitute or source relabelling.

Roadmap docs/roadmap/TASKS.md task5 lines74–86 defines purpose-bound identity, audience, Session and reachable independent bootstrap begin/verify/bind. Task6 MFA/step-up/recovery and later owner activation remain outside this assignment. Current Dispatcher::dispatch (dispatcher.rs around273) still uses PolicySource::unavailable and read-only ports; policy::TrustedServerContext/PolicySource remain private, and fixtures are gated dev07-isolated-harness + debug_assertions + Linux. A Session actor is not a capability/installer/MFA source. Wiring identity alone must not turn missing production prerequisites into ready authority.

## Normative anchors / concrete oracles

Input byte hashes are in API_PROPOSAL.json (H9 snapshot). Read INDEX current-source navigation together with the following exact JSON pointers/sections:

* INTERNAL_PROTOCOLS.json /protocols entries protocol_id IP-internal-identity.write.v1, IP-session.write.v1 and IP-session-refresh-use.write.v1; /session_activity_port, /session_cookie_codec, /limited_session_reauth, /session_restore_invalidation. Owner MOD-02, exact transitions/fields/writers and error enums are authoritative. Proposed Rust names do not widen these ports.
* InternalIdentity schema state ESTABLISHED/DELETION_PENDING/DELETED; session.entity state ACTIVE/BOOTSTRAP/REVOKED; scope TENANT XOR GLOBAL_OWNER. IDs opaque1..128, positive versions/epochs, RFC3339 UTC ending Z. 09_DATA lines143–204 contains identity/provider/session physical fields; lines2342ff session_refresh_use and subsequent constraints define durable old-token replay ledger. Do not infer missing semantic validation from a nullable SQL field or FK alone.
* IP-session.write assignments: access expires=min(issue DB UTC+900s, original hard expiry, last_activity_at+idle). PRIVILEGED/BOOTSTRAP hard8h and idle900s; MEMBER hard7d and idle86400s. Boundaries now==expiry must deny. Refresh never resets original hard bound. Read/status/poll/refresh alone do not touch idle; trusted BUSINESS touch uses DB UTC GREATEST and does not advance Session.version. Full limited reauth requires a real existing factor/proof chain: unavailable prerequisites must deny, not synthetic success or DEV10 MFA implementation.
* OP_SECURITY session-codec section around176 and session-cookie-private schema PrivateCookieFrame: codec1/session_id/secret/credential_generation only; secret32 CSPRNG bytes, canonical unpadded43-char base64url with exact final bits. Both encoded/decoded frame<=512 bytes. Reject duplicate keys, padding, trailing bytes, noncanonical encoding and unknown fields before lookup. Cookie name selects ACCESS versus REFRESH purpose; Secure/HttpOnly/SameSite=Strict/Path=/ and exact Origin/CSRF gates. Resolve literal cookie names/config from accepted transport contract; never invent names, keys or host deployment settings here.
* Credential hashes: distinct SESSION_ACCESS_V1 / SESSION_REFRESH_V1 HMAC domains, codec/session ID/generation/secret and protected configured key version; no raw cookie/frame in DB, DTO, Debug, audit, argv or logs. Current generation is Session.refresh_generation; session permission epoch is not caller authority. Refresh atomically rotates hashes/generation and appends old token hash. Unique(session_id,generation) and unique(hash_key_version,token_hash). Exact original semantic replay returns safe receipt only, no secret/new generation. Changed consumed-token reuse revokes current lineage. Retain refresh-use evidence through original hard_expires_at+7d or longer referenced horizon; this is retention, not renewed authentication.
* CR-02 schemas: establish input is launch_context(max16384), bot_id, resource_id; refresh/revoke input only session_id; read input is empty. All are closed objects. Do not add subject/UID/audience/verified booleans or bearer fields. Results have safe references/version/expiry, never cookie secret. Expected-version/idempotency envelope is distinct from credential admission.
* 12_AUTH_PRIVACY CE-R1-AUTH-01 / exact first-session route; verified Telegram producer section146–206; 08_CONTRACTS FIRST_OWNER branch; FIRST_CONTROL_BOOTSTRAP_BRIDGE.json: stored BOOTSTRAP projects public ACTIVE only with BOOTSTRAP_RESTRICTED purpose. Bootstrap identity ESTABLISHED, provider VERIFIED, nomination ISSUED; no tenant/owner grant. Independent source legitimately has NULL binding epoch/id with exact retained nomination lineage; TENANT/scope label alone does not justify NULL. Restricted authentication8h is separate from nomination/permit<=300s authority. Bridge promoted poststate is evidence of a later independently admitted coordinator, NOT a fixture that DEV10 may seed as produced authority.
* Bootstrap producer: configured server receipt/issuer keys, actual private context/admission/provider policy/nonce/expiry/current identity/generation are required; CREATE_RESERVED or EXISTING_EXACT_BINDING only, no arbitrary provider merge or EXPLICIT_LINK fallback. Context→admission→provider tuple→identity→nomination→session/receipt locks and one primary PG UOW. Initial identity/provider/nomination/restricted session/receipt/audit/idempotency consume commits once or rolls back all. Failure of current trust, audit, DB or readiness cannot be replaced by a body ref/flag.
* Privacy epoch for authentication aliases identity-wide InternalIdentity.identity_epoch, not Profile.privacy_epoch or invented universal watermark. Revoke/current identity/binding/privacy/restore fences are independent of expiry. Restore revokes old ACTIVE/BOOTSTRAP before NORMAL without minting secrets; normal restart does not repeat blanket restore invalidation. Full cold orchestration remains outside DEV10; test the agreed session-owner boundary and fail-closed dependency.

## Exact A–S reassignment at foundation22090ddc

The former working letters are superseded by ENGINEER_PROMPT §6 and CRITERIA.md. All actual product checks remain NOT_RUN. Machine-readable exact mapping: ../fixtures/criteria.json.

| Group | Official criterion | Status |
|---|---|---|
| DEV10-A | clean locked build | NOT_RUN |
| DEV10-B | correct internal identity creation/representation | NOT_RUN |
| DEV10-C | verified provider-subject binding | NOT_RUN |
| DEV10-D | unverified subject rejected | NOT_RUN |
| DEV10-E | conflicting binding rejected | NOT_RUN |
| DEV10-F | correct audience binding | NOT_RUN |
| DEV10-G | incompatible audience rejected | NOT_RUN |
| DEV10-H | valid Session creation | NOT_RUN |
| DEV10-I | invalid/expired Session rejected | NOT_RUN |
| DEV10-J | revoked or stale generation rejected | NOT_RUN |
| DEV10-K | BOOTSTRAP Session restrictions | NOT_RUN |
| DEV10-L | no client UID/scope/audience privilege escalation | NOT_RUN |
| DEV10-M | product/OP separation | NOT_RUN |
| DEV10-N | transaction and mandatory audit consistency | NOT_RUN |
| DEV10-O | no secrets/session credentials in diagnostics | NOT_RUN |
| DEV10-P | existing Registry/Dispatcher integration without bypass | NOT_RUN |
| DEV10-Q | missing authority remains fail-closed | NOT_RUN |
| DEV10-R | preserve DEV01–09 and frozen D2 | NOT_RUN |
| DEV10-S | actual Source/Delivery qualification applicability | NOT_RUN |

## Fixture and real-PG design (no fixtures published or executed yet)

Use independent synthetic identities A/B, same decimal provider subject in two distinct audiences, revoked provider tuple, exact live/revoked nomination sources and TENANT/GLOBAL_OWNER/op namespace collisions. Private credentials generated in memory only; only nonsecret observed facts enter evidence. No example hash from first-owner bridge is a usable secret/credential/verified proof.

Boundary cases: ID lengths0/1/128/129; launch16383/16384/16385; cookie encoded and decoded511/512/513; invalid UTF8/JSON duplicate/nested extra/padding/final-bit aliases; generation0/1/overflow, bool versus integer; expiry now-1/now/now+1, hard before/after access/idle; class changes never extend original lifetime. Use authoritative injected clock at pure-policy tests, and DB UTC in real transaction tests. Exact clock-skew/freshness limits for each provider producer must be read from that producer's D2 contract, not copied from separate OP login TTLs.

Real PG cases require actual schema and owner methods after seams: establish persistence and same verified tuple contention; refresh/refresh same semantic key and different-key consumed reuse; refresh/revoke race; stale CAS; audit-denied and DB-error rollback; commit acknowledgment loss followed by safe receipt read; restart reads stored hard/idle/epochs and refresh ledger. Capture before/after affected rows, immutable receipts/audit/idempotency and emitted safe fields. Prove no second identity/session/generation, no orphan successful receipt, no stale credential revival. No SQL seeding of the poststate under test. Fixtures may provision prerequisite trusted producer policy/key configuration explicitly through agreed isolated adapters; missing producers remain a precise dependency, not a mocked authority claim.

S5 waits only on concrete Rust seams, migrations/owner UOW, reachable synthetic trusted issuer/context/assertion verifier, protected CSPRNG/hash-key delivery and transport-private cookie sink. Do not create implementation shared types now. API_PROPOSAL Q1–Q6 are exact candidate signatures/imports for coordination, not established imports. Trusted values must be sealed; public compile-negative clients should fail to construct/serialize private admission/context/cookie containers. Reuse actual DEV08 UOW; naming a fake ExistingUnitOfWork or source_changed boolean is not implementation.

## INT06 reporting preflight before expensive qualification

First exercise tiny synthetic root+DEV09+DEV08+older nested packages, without old product bodies. Declare distinct result DTOs: producer raw RESULT, collector compact verification manifest, native facts receipt, inventory and delivery proof; never unpack one as another. Actual API smoke must call real collector return types and runner failure paths, not duplicate its implementation in test expectations. Trigger the historical compact-manifest/ordinary_names mismatch and require a typed/explicit boundary rejection.

Preflight cases: exact Source tree/control pins/imports/paths; proposed versus frozen authority; source/control/workflow byte agreement; absent/extra/duplicate output, symlink/FIFO/unlisted directory; malformed/type-confused nested RESULT and missing raw counters; wrong counter/boolean exit/row missing+duplicate/source mismatch; safe stdout step/id/exit/class; child timeout/nonzero; exceptions before output creation, during postprocess/cleanup, collector and upload failures. Verify preserved finite guard-checked PARTIAL or fixed safe metadata on privacy block. Do not hash/copy secret-bearing values first, echo unchecked exception messages or mark PARTIAL READY. Preserve primary failure and mark genuinely unknown inner cause UNKNOWN.

Only then freeze a new DEV10 Source/control and run actual product qualification. Pin exact H9 baseline and unchanged old bytes without editing old validators/fixtures/expectations. Retained inventory counts are Counters with ignored/profile attribution, not totals to sum. Keep build/list/API-smoke/product/PG/report-selfcheck results separate. Capture exact source/tree/clean before/after, argv/exit, binary hashes, real producer readiness, DB/cleanup observations and artifact digests. New DEV10 code cannot inherit C2 body execution claims. Root owns source/control freeze, expensive CI authority, D10/H10 delivery and shared root documents. Default metadata tests do not certify identity/session behavior.

## Deliverable verification / handoff

This preparation publishes exactly two own files, preserves all H9 entries and D2 tree, and validates JSON/source references only. No cargo/build/native/PG/legacy/product tests, fixture writes, CI, source/control freeze, production or independent audit. Once Chief supplies official prompt/seams/ownership, reconcile letters and bind imports before the sole-owned dev10 integration target or qualification implementation. Current proposal is ready for that review; no package-wide stop is requested. achieved_level=NONE; production_ready=false. Existing five streams only; no subagents/additional AI/cloud sessions/workers/reviewers/sixth stream/delegation. S5 IDLE after publication pending Chief seams.
