# DEV-10 normative matrix

| Criterion | Owner | Normative primary |
|---|---|---|
| DEV10-A | S5/Chief | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-B | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-C | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-D | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-E | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-F | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-G | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-H | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-I | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-J | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-K | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-L | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-M | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-N | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-O | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-P | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-Q | S1/S2/S3/S4 plus S5 exact-case witnesses | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-R | S5/Chief | Frozen D2 current graph; ENGINEER_PROMPT §6 |
| DEV10-S | S5/Chief | Frozen D2 current graph; ENGINEER_PROMPT §6 |

Detailed exact case/producer/row/audit mapping must use original criterion meanings; preliminary S5 working letters are superseded, not acceptance results.

## Exact expected behavior and required witness

Paths below are relative to the immutable `docs/d2/v2/` normative root. `INTERNAL_PROTOCOLS.json` and its named protocol IDs define writer/currentness obligations; the corresponding `schemas/` files define closed data shapes. API_SEAMS records concrete private implementation choices where D2 does not fix literals. These are acceptance requirements, not completed executions. Final ACCEPTANCE_RESULTS must cite actual frozen-Source artifacts and measured exits for each row.

Actual witnesses may come from distinct final-Source module, native and inherited regression profiles, with their scopes recorded separately. DECISIONS D10-09 defines the N composition witness using the actual same-kernel inherited uncertainty cases plus new Session atomicity/delivery and source/type review. It does not label an unexecuted new Session-specific network fault as passed.

| Criterion | Frozen normative input | Expected result and actual witness required |
|---|---|---|
| A | ENGINEER_PROMPT §6–8; accepted H9 build graph | Clean exact X10; actual locked builds and discovered inventories. New product code executes on X10; historical component builds alone do not pass A. |
| B | `schemas/internal_identity.entity.schema.json`; `IP-internal-identity.write.v1`; `09_DATA.md` | Opaque server allocated internal ID, positive version/identity_epoch and canonical state/time; actual SQL identity matches verified same-UOW plan. Telegram/OIDC identifiers cannot substitute for internal ID. |
| C | `schemas/provider_binding.entity.schema.json`; `IP-provider-binding.write.v1`; `12_AUTH_PRIVACY.md` | Exact verified (provider,audience,subject) tuple joins the resolved current ESTABLISHED identity; genuine signed isolated source and actual persisted row comparison. Schema validity alone creates no verified source. |
| D | `12_AUTH_PRIVACY.md`; `bootstrap_telegram_identity_source` | Forged/tampered/unverified source cannot construct the sealed proof or cause identity/Session writes. Compiler boundaries and actual verifier negatives identify their exact sources. |
| E | `IP-provider-binding.write.v1`; `09_DATA.md` | Repointed, cross-audience, stale, REVOKED or orphan binding is rejected; revoked is not absence. An exact same current binding may be reused without changing identity. Actual conflicting data must not be silently relinked. |
| F | `12_AUTH_PRIVACY.md`; `schemas/session.entity.schema.json` | Actual current audience source and lineage retained: BOT_BINDING carries binding ID/epoch; INDEPENDENT_BOOTSTRAP has both null and actual nomination. Observer checks joins to the actual verified producer. |
| G | `12_AUTH_PRIVACY.md`; `08_CONTRACTS.md` | Wrong audience/profile/source context and incompatible selectors deny before handler mutation; full same-primary snapshots remain equal. No implicit cross-audience identity merge. |
| H | `schemas/session.entity.schema.json`; `IP-session.write.v1`; `12_AUTH_PRIVACY.md` | Persist all 27 fields consistently. Initial version/session_epoch/refresh_generation=1; privacy_epoch aliases identity_epoch. Member hard=created+604800s, idle=86400s; privileged/bootstrap hard=created+28800s, idle=900s. Access <=900s and capped by original hard/idle. Credentials delivered only after actual confirmed commit and fresh output checks. |
| I | `12_AUTH_PRIVACY.md`; `session_cookie_codec`; `schemas/session-cookie-private.schema.json` | Invalid purpose/HMAC/encoding or applicable expiry denies, including equality. Canonical unpadded frame secret32bytes and encoded/decoded <=512bytes. Unknown secret for victim ID cannot revoke it. Real PG boundary faults are labelled test setup; canonical issuance remains separately checked. |
| J | `IP-session.write.v1`; `IP-session-refresh-use.write.v1`; `schemas/session_refresh_use.entity.schema.json` | Revoked/stale identity, binding, privacy, Session/key/refresh generations deny. Refresh rotates both secrets atomically, saves immutable old-hash ledger, version/generation and receipt/audit; original hard/idle not renewed. Exact replay has no cookies/writes. Genuine changed consumed refresh revokes; forged token preserves victim. ACCESS expiry does not invalidate genuine denial-only consumed-refresh evidence while original hard/idle are valid. Ledger retention=original hard+7d, no authority extension. |
| K | `schemas/CR-02.bootstrap.session.establish.v1.schema.json`; `12_AUTH_PRIVACY.md` | Stored BOOTSTRAP/BOOTSTRAP_RESTRICTED/BOOTSTRAP, proper global-owner nullability, exact private final consumption in same UOW. Public ACTIVE projection does not promote purpose/tenant rights. Session8h differs from nomination/permit300s; no full first-owner activation/MFA substitute. |
| L | `08_CONTRACTS.md`; `12_AUTH_PRIVACY.md` | Client UID/scope/audience/authority fields or duplicate/unknown fields cannot grant authority. Actual Registry/schema/policy rejects with zero handler entry and no durable mutation. |
| M | `OP_SECURITY.md`; `12_AUTH_PRIVACY.md` | Product verified subject/Session cannot become OpPrincipal, OP session, MFA/JIT/case authority; OP/installation issuer cannot mint product proof. Exact producer/type boundaries and negative behavior must be observed. |
| N | `IP-session.write.v1`; `IP-session-refresh-use.write.v1`; accepted DEV08 UOW | Identity/provider/consume/Session/ledger/receipt/audit mutations are atomic under real locked current sources and CAS. Required audit failure and rejected COMMIT leave complete snapshots unchanged and withhold credentials. Commit NotAttempted/Rejected/NotConfirmed/Confirmed remain distinct. Required full retained Session guard runs at fresh DB UTC before existing kernel terminal. |
| O | `session_cookie_codec`; `12_AUTH_PRIVACY.md`; `OP_SECURITY.md` | Actual new public output excludes bearer/cookie/key/DB credentials and private verifier/provider snapshots. Full rows compared privately; public bounded facts/counts/equality only. Transparent corrected historical copies retain original/new hashes and original failed/successful subjects/exits. Redaction does not invent an execution. |
| P | `08_CONTRACTS.md`; accepted DEV09 Registry/Dispatcher | Real positive Bootstrap/Member/refresh/revoke uses same bounded lookup→schema→policy→handler→checked output stages. No raw writer success substitute, alternate registry/router or caller-built admit/completion. Cookie sink remains private until Dispatcher release. |
| Q | `ordinary_readiness_guard`; `12_AUTH_PRIVACY.md`; accepted DEV09 authority boundary | Missing production source/current issuer/key/installed capability/MFA/readiness stays explicit unavailable/deny, zero handler calls where admission fails. A genuine ordinary Session authenticates identity but does not grant unavailable action policy. Closed isolated profile cannot become production authority. |
| R | ENGINEER_PROMPT §7; complete H9 and frozen D2 | Complete Git-entry preservation with explicit reviewed narrow runtime delta; old code/tests/fixtures/qualification/evidence and D2 unchanged. Actual old profiles execute on X10 with unchanged expectations; separate counts retained. C2 historical failure and C3 retained provenance remain historical. |
| S | ENGINEER_PROMPT §8,11; CLOSURE_CONTRACT | Exact X10/tree, reviewed full inventory and external Control bound to official actual run. Original artifact/run/job/hash readback; append-only Delivery/Handoff preserves every Source entry and all consumed inputs. A report-only tail does not silently change the tested source. |
