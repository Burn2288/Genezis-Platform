# DEV-10 S1 — Identity normative preparation

Status: PREPARED_FOR_CHIEF_SEAMS, implementation NOT_STARTED. Existing S1 personally; no subagents, new AI sessions, workers or reviewers. Only this file and API_PROPOSAL.json are delivery scope. New direct DEV10 assignment supersedes historical DEV10 bans only within assigned scope. No code/shared-root changes or full CI; no merge/deploy/production/DEV11/MFA/recovery/owner activation/tenant authorization/live Telegram. achieved_level=NONE; production_ready=false. No progress credit self-awarded; DEV09 percentages do not transfer to DEV10.

## Exact retained base

H9 `727ee179efd78ce10e06d18e231d5b44d88e395a`, tree `1847decaefc98e93c0f82366f4b040f78c38de99`, verified before creating branch dev/dev-10-stream-1-prep. Accepted candidate4c2d6210c4f6e6ad2e6f208fa4bf4f6a6f19a5b0, D9 44f55577b6ab719c95a8bc6704651a1d391bd5d8 are retained history, not substitute DEV10 test subjects. Main e235e7c6 is not a reset base. Frozen D2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f remains byte-identical.

Retain 354 ordinary, retained310 Counter,193 isolated,43 native,57 module,19 tamper,4 compiler,25 package inventories separately; never sum profiles. Prior C2 run47159649900 remains FAILED/PARTIAL; C3 read-only47183520131 does not qualify new identity code. This preparation runs no product tests and claims no runtime acceptance. Consumed-file SHA256 inventory is embedded in API_PROPOSAL.json.

## Normative findings and requirement mapping

| Assigned criterion | Exact normative anchor | Required S1 behavior |
| --- | --- | --- |
| B/C identity and provider boundary (labels provisional until Chief full prompt) | TASKS.md task5; INTERNAL_PROTOCOLS IP-internal-identity.write.v1 writes.id/state/identity_epoch; internal_identity.entity.schema.json | Operational purpose-bound UID is an opaque service-generated identity, not Telegram ID, public profile or client UID. Creation is ESTABLISHED/version1/epoch1 from exact reserved UID. Identity states are ESTABLISHED/DELETION_PENDING/DELETED; never invented ACTIVE. |
| B/C exact provider binding | IP-provider-binding.write.v1 writes/guard/coordinator; provider_binding.entity.schema.json; AUTH DOC-P01 “Fixed producer and trust chain” | Binding is protected exact provider/audience/provider_subject with current VERIFIED state. TELEGRAM subject comes from cryptographically verified profile.id, positive exact <=2^53−1 and losslessly decimalized. OIDC sub, username, getMe and unsigned user objects do not substitute. |
| E current epoch and conflict | AUTH DOC-P01 CREATE_RESERVED/EXISTING_EXACT_BINDING; IP-internal-identity.write.v1 guard/restore; §08 proof epoch semantics | Reuse requires current ESTABLISHED identity and exact current VERIFIED tuple, same audience/current identity epoch. Preserve loaded identity/binding IDs, version, verified_at and epoch. Revoked tuple is not absence. Missing/current-watermark unavailable denies; no reset, merge, recovery or re-point. |
| M purpose/privacy separation | AUTH “Authority and wire surface”, “Profile and handle dictionary”, “Privacy scope and restore”; §08 | Identity establishes actor only, not capability, stronger assurance, owner/tenant/OP privilege or public discoverability. Public profile is voluntary separate aggregate; public profile deletion does not silently delete operational membership. No global identity directory or arbitrary resolve-by-UID API. |
| N storage boundary portion | IP identity/provider transaction/retry; AUTH “Nomination, binding and one atomic bootstrap session”; §09 writer/first-owner UOW | Same primary UOW validates source/current rows, consumes once and creates/resolves identity/provider/nomination/restricted Session/receipt/audit/dedup atomically. Failed validation or mandatory audit rolls back all local writes/consume. Same semantic key reauthorizes original visible receipt; changed payload conflicts. |

Criterion letters are assignment references, not invented final A–N definitions. Chief full DEV10 prompt/seams remain controlling.

### Exact creation, reuse and lifecycle

ST-146 is ABSENT→ESTABLISHED on verified provider assertion and purpose-bound eligibility. ST-147/148 deletion transitions are ESTABLISHED→DELETION_PENDING→DELETED. ST-149 creates VERIFIED provider binding; ST-150 revokes it. These are owner-only internal entries, not arbitrary public command IDs. Schema validation alone cannot prove trusted source_records or cross-field equality.

CREATE_RESERVED reserves random UID in private admission before InternalIdentity insertion; unique live exact provider/audience/decimal-subject reservation serializes races. Commit uses that exact reserved UID, never a replacement chosen by caller. EXISTING_EXACT_BINDING preserves the live identity/epoch and original binding row/version. REVOKED, identity deleting/deleted, mismatched reservation/audience/current epoch, foreign binding or changed source must reject. EXISTING_EXPLICIT_LINK is historical WIP, not an accepted producer: fail IdentityConflict. No generic verified identity compatibility receipt creates Telegram binding. Epoch changes invalidate retained proofs/sessions; do not refresh issuance snapshots in place.

Provider/entity schemas allow bounded string fields, but concrete Telegram producer adds strict numeric/source semantics. Do not infer broad identity merge from permissive entity shape. Opaque UID bounds1..128, positive versions/epochs and UTC Z timestamps use existing contracts; bigint adapter overflow must reject explicitly, not impose new logical machine caps on all metadata.

### Producer prerequisites and first-owner route

TASKS task5 explicitly requires independent reachable begin/verify/bind producers, not only structs. Frozen INDEX selects accepted sources; FIRST_CONTROL_BOOTSTRAP_BRIDGE.json is documentary route/vector evidence, not a credential or live verifier.

S2 must supply independently installed current BootstrapTelegramPolicy, exact deployment audience/origin/client, fixed issuer/JWKS/RS256, trusted current signing/MAC key references, nonce-bound signed profile.id verification and replay protection. Missing actual registration/origin/issuer/key/current policy denies. Raw JWT must be bounded, reject duplicate keys/unknown critical headers/supplied key URLs, verify RSA>=2048, exact iss/aud/nonce/iat/exp; cache<=60s and bounded refresh. No local signature over client claims masquerades as Telegram verification. Names/phone/profile URLs/raw JWT are discarded. BYOB initData is separate and not implemented by independent bootstrap.

Begin creates only context (300s, nonce256, hash-only initiator/CSRF, same-origin cookie); verify creates reservation/admission/candidate, not Identity/Session/owner. Nomination issue requires authenticated installed issuer scope/current policy and independently selected project. Bind and final receipt require exact current nomination/candidate/context/issuer/key joins. Initial ISSUED nomination with assigned reviewer is not completed independent review. S1 receives sealed producer evidence, never a bool/client serialized receipt/source_value accepted as proof.

Consume lock order is context→admission→provider tuple→identity→nomination→session/receipt. Same-UOW current auth_generation/privacy/revocation/identity/policy/key/expiry checks and once-only consume create/resolvе identity+provider and restricted session. Original bootstrap authentication hard bound8h, idle900s, access=min(issue+900s,hard,idle); 300s nomination expiry does not renew project authority. S3 owns these clock rules; S1 supplies identity snapshot and same-source binding, not new TTLs.

First-owner route continues restricted session→STAGED project→independently reviewed permit→factor enrollment→fresh proof→FIRST_OWNER atomic activation. DEV10 must preserve restriction and deny owner activation absent later prerequisites; do not implement the later steps here. Exact first-owner capability is created only in that later UOW. No OP, active tenant or BYOB control follows identity success.

## Proposed typed seams (not implemented)

API_PROPOSAL.json records exact candidate types/signatures. Principle: public selector/comparison wrappers are metadata; trusted evidence types have private fields and no Deserialize/public constructor/from IDs/from bool. Prefer concrete sealed S2 producer and S4 owner access rather than public extensible verifier/storage traits. No new dependency proposed by S1.

S2 owns VerifiedIdentityAdmission provenance and revalidation. S4 owns locked CurrentIdentitySnapshot/absence+reservation and UOW completion. S1 validates an opaque IdentityResolutionPlan (CreateReserved/ReuseExact); it is provisional, not success/authority. S3 consumes only sealed committed identity reference plus its own session-purpose admission. Chief must choose exact lifetime/current-check token so a caller cannot replay valid detached snapshot across request/UOW/generation. IDs/versions/hash equality alone do not establish provenance.

H9 DEV09 PolicySource ordinary constructor remains unavailable and DEV08 product transaction gate remains closed. Neither synthetic policy fixture nor FixtureActor can mint product identity. Preserve these files; request changes only through their owner/Chief if later integration genuinely requires them. No raw SQL/global store or transaction ownership escapes to identity consumer/handlers. Actual S4 storage semantic commit and lost-ACK statuses must remain explicit; a plan or COMMIT-not-confirmed response is never claimed rollback/success.

## Meaningful targeted tests after seams/code

All below are NOT_RUN now. New exact DEV10 input changes require actual new tests.

1. Verified CREATE_RESERVED produces exact reserved random UID distinct from Telegram decimal subject, canonical state/version/epoch and original source timestamp. No profile/capability created.
2. Current exact VERIFIED reuse preserves identity/binding IDs/version/verified_at/epoch without extra rows or updated lifetime. Repeated semantic key returns original currently disclosable receipt; changed payload conflicts.
3. Wrong audience/provider/subject/identity/epoch/source/request/UOW and current revoked key/policy/auth_generation/privacy barriers deny with zero writes/consume. REVOKED tuple cannot trigger create. Deleting/deleted identity and missing authoritative current source deny.
4. Competing different semantic keys for one tuple/reservation yield one durable identity/binding; replay never generates a second UID. Actual PG unique/lock observations, not in-memory map assertions, establish storage claim.
5. Required audit failure rolls back identity/provider/nomination/session/consume/receipt together. Real commit/lost ACK and restart recover original receipt with honest commit knowledge and no bearer re-emission/new TTL.
6. Client UID/verified=true/source_records/provider subject/profile IDs and generic signed identity cannot construct trusted admission; compile-negative probes fail specifically at private API boundary. Default source stays AuthorityUnavailable, no fixture factory product path.
7. Stale identity epoch/current revoke between verify/plan/commit denies; exact-reuse never resets epoch. Restore applies external current revocation/privacy first.
8. Redacted Debug/errors/events contain no raw assertion, subject, profile, cookie, key/secret or foreign identity existence detail. Schema invalid/unknown fields reject at actual producer boundary; no public profile/directory added.
9. S3 proves restricted identity cannot authorize STANDARD/tenant/OP/owner flows. Integration uses actual producer→S1→storage→session, not hand-built authority DTOs or old C3 read-only evidence.

## Handoff / remaining decisions

Prepared substantive normative/API scope only; runtime implementation awaits Chief approved ownership/seams. Need exact S2 provenance and source arms; S4 same-primary UOW/current locked records/unique reservation; S3 committed-reference/session clock/current epoch contract; S5 exact new producer and PG/negative/privacy qualification. Installed real authority prerequisites remain missing until independently supplied; finite isolated fixtures must be explicit and cannot claim production readiness.

Preparation checks only: JSON parse, owned-path diff, exact base/frozen-tree unchanged and whitespace. No compilation/product/fullCI repeated. One exploratory read requested nonexistent STATE_TRANSITIONS.json; corrected to actual STATE_TRANSITIONS.csv from INDEX, no missing normative input inferred. After publication S1 IDLE awaiting Chief seams.
