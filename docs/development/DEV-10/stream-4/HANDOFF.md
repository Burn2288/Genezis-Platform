# DEV-10 S4 addressed handoff — IDLE

Functional Source: `92d6ef36991acb54ce5ae51edf6958a57bf59663`, tree `78dad2574283477145b120615d25e709fc163d65`, reachable through `check/dev-10-s4-composed`. Delivery/report correction is the commit containing this handoff on `dev/dev-10-stream-4`; it does not change that executed Source or claim a freeze.

Actual finite bootstrap/member establish/access-authenticated revoke/current-refresh/consumed-refresh replay and reuse paths use the SAME existing Registry/Dispatcher, actual S1/S2/S3 seals and S4 same-primary kernel. All three writers require actual retained SessionCommitGuard; terminal revalidation checks all27 persisted fields, actual current identity/privacy alias/config/source and credential basis. No fabricated AuthenticatedSession, caller trust flags, FixtureActorA conversion, second pool or raw COMMIT.

Addressed functional checks at the Source above:

- Selected identity scope:23 passed,16 explicitly ignored native tests,224 filtered,exit0.
- Changed command_dispatch namespace:44 passed,219 filtered,exit0. This is not a relabel of retained43 profile; profiles are not summed.
- Default locked/offline runtime check:exit0.
- Shared Dispatcher refresh/replay/guessed-consumed-secret/reuse and expired-ACCESS/lost-delivery-response scenarios:each1 actual native test passed, nested exit0,UID10001,real TLS PG/resolver/crypto/current checks, actual receipt/audit joins and both refresh unique constraints, observed private8-table states and verified cleanup. Exact binary/driver/schema/source pins and bounded public facts:FINAL_ADDRESSED_FACTS.json.

D10-INT03 is report-only. Current affected public diagnostics are **redacted copies, not original raw bytes**. Original private bytes remain in the private workspace with SHA256; original Git history is preserved. Public copies remove provisioning argv, verifier hashes/provider subjects and raw DB diagnostics, retaining safe labels/counts/private full-state equality and actual source/tree/binary/exits/SUCCESS/FAILED. New public byte inventories and per-file original/private→public hashes are in PUBLIC_DIAGNOSTICS_CORRECTION.json; validation is PUBLIC_DIAGNOSTICS_VALIDATION.json. The former broad implication that credentials never used argv is withdrawn: earlier private provisioning did use argv. Current recorder provisions private files and generates private fixture values. No product was rerun for redaction.

The earlier Root hypothesis about Revoke/ReuseRevoke conflation was withdrawn; this handoff does not claim such a bugfix. Current/consumed REFRESH and ACCESS logout have their actual distinct credential bases.

No main/D2/DEV09 changes, deployment, DEV11 or audit2. Main observed `e235e7c64d75cbc8a2023b845ddb889b8168989c`; frozen D2 subtree `edc8f929ceea476e7a3a269e6417b69d10247f5f`. General production capability/MFA/limited-reauth/restore controller/owner activation/real BUSINESS-touch producer remain unavailable as required by the bounded package. No production readiness or independent audit PASS claimed: achieved_level=NONE,production_ready=false.

Status: **IDLE** after publication. Chief owns full CI, source freeze, integration and acceptance. No new task or agent/session was started.
