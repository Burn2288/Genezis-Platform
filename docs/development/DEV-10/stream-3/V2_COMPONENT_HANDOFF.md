# S3 V2 component delivery — ready for integration, not stage qualification

DEV10 [░░░░░░░░░░░░░░░░░░░░] 3% last Chief-confirmed, Δ0pp. S1 [░░░░░░░░░░░░░░░░░░░░] credit pending Chief; S2 [░░░░░░░░░░░░░░░░░░░░] credit pending Chief; S3 [░░░░░░░░░░░░░░░░░░░░] IDLE / current component delivered, credit pending Chief; S4 [░░░░░░░░░░░░░░░░░░░░] integration ACTIVE; S5 [░░░░░░░░░░░░░░░░░░░░] qualification ACTIVE. Empty component bars mean no self-awarded percentage, not no implementation. Peer completion not reassessed. No independent audit verdict.

## Exact source and scope

Chief V2 consumed at158a6ac7633d8305b51744f65b71ed0454090d22. Existing base22090ddc/fullH9 preserved. Owned final code source `c3af0cd36f1a3f5cd101956172bc242d6d98aa66`, tree `72a85d17e43cc7b361a26cef4a3783a8e0b5a1d3`. Only identity/session.rs and stream-3 documents/evidence differ from the assigned22090ddc on the owner branch. No source owner crossover, Cargo/lock/vendor change, main/frozenD2/DEV09 ref mutation, subagent/additional AI/cloud session/reviewer/delegation.

Actual tested composition `dfd795ac74092b967bf9d687301b8ea953ac4c5b`, tree `09ddf8bdc663dbb354219fa09318b6c0c8d13c1d`, published on dev/dev-10-s3-check. It contains exact S1 `1c067e13dd3cfcc3c86f664834441964c1d7b1ea`, S2 audience blob from `7b66441fe2c8a8c47428b4937034908c4b823bad`, S4 `78da3a539958bf73f7a8e74f30f9a6f84e2494c3`, and byte-identical owned Session source. S2 accumulated branch caused add/add composition conflict; merge was aborted and its one exact audience blob integrated without editing any peer byte. This test composition is not a Source freeze or production candidate. Delivery adds evidence/docs only; no self-SHA embedded.

## Implemented boundary

All27 canonical fields, exact stored Active/Bootstrap/Revoked, purpose/class/scope/audience lineage/epochs, redacted private frames/authentication/change/pending delivery. Strict512 encoded+decoded canonical frame, duplicate/unknown/padding/trailing-bit rejection, exact32-byte secrets, constant-time hmac0.12.1 verification over Chief CodecV1. Positive integers remain logical exact values; frame/PG representation failure is explicit.

Approved pre-lock path is now actual code: S4 CookiePreflight from genuine S2 ingress; move-only PreparedSessionMac resolves exact mounted ref/version through existing Resolver before UOW, initializes private HMAC state and drops exposed raw bytes. Exclusive operation borrow fences same-resolver epoch mutation; it is not external DB authority. No resolver/file call occurs in Session planning/authentication/commit/output. Service requires genuine current same-UOW config/source/DB UTC/ingress; current config check is callable at the actual S4 commit gate and output authentication repeats it in a new UOW. No production config/key/name default or public raw-key/success factory. Tests' connection helper separately resolves DB credentials before beginning each UOW.

Frozen privacy alias identity_epoch is retained and independently checked against actual current identity. Deadlines are8h privileged/bootstrap,7d Member, idle900/86400, access900capped, equality denies. Read/refresh/poll never touch idle/hard; Member idle is not access TTL. Bootstrap public ACTIVE projection cannot change stored BOOTSTRAP/purpose or grant tenant action. No bootstrap refresh/promotion/full MFA/limited reauth/restore controller implemented.

Same-open-UOW plans consume real S1 ResolvedSubject and real S2 proofs. Finite application profile is feature/debug/Linux only, actual verified ApplicationTenantA, stored Member/Standard/Active and fixed nonproduction tenant metadata; no production tenant capability. Refresh rotates both secrets/generation with a same-TX old-hash ledger; exact replay produces a PRIVATE marker for actual saved receipt, with no pending cookies/new TTL. Actual consumed-secret HMAC is checked before either replay or ST-274 denial-only revoke. Unknown tokens cannot construct a change. Pending delivery requires actual matching CONFIRMED S4 receipt plus current committed-row MAC/version/generation checks; replay/uncertain/rejected paths cannot issue guessed bearers.

## Actual execution results — separate profiles

| Scope and exact raw record | Actual result |
| --- | --- |
| [compose10 default](evidence/compose-10/DEFAULT_RECORD.json) | locked/offline13 passed,0failed,0ignored,217filtered; exit0 |
| [compose10 feature](evidence/compose-10/RECORD.json) | locked/offline14 passed,0failed,2explicitlyignored,239filtered; exit0 |
| [mounted03](evidence/mounted-03/RECORD.json) | ignored custody case explicitly invoked:1passed,0failed; exit0; actual process UID10001, file UID10001/mode0600, real Resolver/key/prepared MAC, missing-key and retired-epoch denials |
| [refresh-pg03](evidence/refresh-pg-03/RECORD.json) | ignored real PG case explicitly invoked:1passed,0failed,254filtered; exit0; actual PostgreSQL16.8/TLS/Resolver/S1/S2/S3/S4 |

Do not sum profiles or transfer older pure10/peer passes. All four final rows bind the SAME stable composition/binary inputs above (default separate executable). Earlier compose03–09 subjects retain their own counts/failures; no overwritten attempts. Warnings are retained, not a clean-lint claim.

The native PG witness uses actual creation/rotation/private confirmed delivery, actual sealed ledger and actual saved receipt↔audit query. Old access denies/new access authenticates; exact request replays original receipt/version/generation without another mutation; an actual fresh random unknown secret for the exact victim ID/old generation returns InvalidCredential, then a NEW locked read still shows ACTIVE/version2/epoch1 and valid current access. Only the real old secret with a changed request makes the revoke plan and committed REVOKED/version3/epoch2/generation2. Original hard/last_activity are unchanged. No seeded asserted Session/unchecked context replaces issuance.

Independent fixed SQL observer (redacted, no cookies/keys/stored hashes/provider subjects) confirms actual counts: identity1/provider1/Session1/ledger1/reservation1, current_epochs0/bootstrap_consume0, receipt3/audit3; receipt versions[1,2,3], old ledger generation1→2, retention=hard+7d, old/current hashes differ as a boolean. Assertions are [ASSERTIONS.json](evidence/refresh-pg-03/ASSERTIONS.json). This is an internal component semantic proof; positive application/refresh Registry/Dispatcher facade qualification remains S4/S5 work.

## Failed attempts retained and cleanup

pure01 exact-number serde compile failure, compose01/02 peer compile failures, compose04 incorrect assumed root custody witness12pass/1fail/1ignored remain raw. Correct custody negative uses explicitly unsafe directory; real mounted success is separately executed, with no weaker Resolver guard. Python editing substring failure occurred before file write; corrected before compile. One missing-object composition merge was retried only after fetch; later S2 add/add merge was aborted and exact source blob selected, not hand-edited.

mounted01 exit127 due copied executable permissions; mounted02 driver-only permission correction passed; mounted03 repeats on final actual producer/source dependencies. refresh-pg01 failed before image/create/schema/product because the requested image was absent on the selected managed Docker socket. Its original cleanup_verified=false is retained; separate RECONCILIATION verifies the never-created network absent. refresh-pg02 used the cached image's unintended entrypoint and failed GLIBC loader before entering the test; schema existed but no product writes, before/after snapshots retained. refresh-pg03 explicitly selects /bin/sh and the actual host runtime loader/libraries; product test executes successfully. No product body was rerun solely to repair reporting.

All owned containers/networks/private certificate dirs were removed and absence checked. The actual random MAC key/DB credential exist only in private container tmpfs/layer, never argv/env/host artifacts/log. No raw bearer material in assertions or output. The first unshare capability probe failed on read-only uid_map and sudo was absent; no ownership check was relaxed. Existing managed Docker was used for actual custody instead. No image/version upgrade or host port was needed.

## Remaining and status

Current S3 module/component work is delivered and IDLE for Chief/S4 consumption and concrete corrections. Resolved V2 privacy/pre-lock/ledger-retention issues replace the historical blocked status. Remaining overall work: exact application/refresh/revoke/activity Registry/Dispatcher facade and end-to-end matrices through S4/S5; stage-wide existing regressions, reporting/source/control/final Delivery applicability and authorized final qualification. No fullCI/freeze launched by S3. Missing ordinary production issuer/ingress/config/current capability remains unavailable; full first-owner/MFA/stepup/recovery/tenantauth/BYOB/liveTelegram/MiniApp stay outside. Native component evidence is not READY_FOR_DEV10_AUDIT or independent PASS. DEV09 retained354/310/193/43/57/19/4/25 profiles and C2 FAILED/PARTIAL/C3 retained provenance remain unchanged. achieved_level=NONE;production_ready=false.

Delivery whitespace scope: whole-baseline git diff--check reports original raw stdout/stderr EOF blank lines; these original bytes are retained. Authored Rust/docs/scripts/JSON check exits0. See evidence/V2_WHITESPACE_SCOPE.json; no global clean-diff claim or raw trimming. Source formatting exits0.
