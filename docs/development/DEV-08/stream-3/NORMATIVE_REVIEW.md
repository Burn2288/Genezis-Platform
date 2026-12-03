# S3 DEV08 normative review — idempotency foundation

Design-stage delivery only, no source changes/tests. Exact base
 e235e7c64d75cbc8a2023b845ddb889b8168989c /
8469aac530d9547a8c3395fcc753841fee5a2dba. D2 subtree
edc8f929ceea476e7a3a269e6417b69d10247f5f. New DEV08 authorization supersedes
historical DEV08 prohibition; main/merge/deployment/DEV09 remain excluded.
Personally executed; no agents/reviewers/new AI sessions. Chief owns AGENTS.md
update and common ownership/API_SEAMS; S3 does not edit that foreign file.

## Exact normative anchors and disposition

All paths below are frozen docs/d2/v2 unless stated otherwise. Line numbers refer
to this exact base; INPUTS.json pins hashes. Requirements are preserved, not
replaced by the infrastructure test contract.

| Source / requirement | Implication for S3 |
| --- | --- |
| 03_ARCHITECTURE.md:80,88,92; TX-01 ownership | Admission reserves replay identity; mutation/result/event/required audit share one SQL commit. One semantic key binds one payload; replay visibility is current. Registry resolves child identity. |
| 10_DELIVERY_STATES.md:13 | Key=(tagged scope,actor,trusted child,contract version,target,key); NULL absent-create, no empty target collision; digest includes canonical input/target/expected version; seven-day receipt horizon; deletion/revocation rechecked. |
| 09_DATA.md:529–546 | Existing logical IdempotencyRecord fields/types; no new domain record. id/version/UTC/actor/command/target/client_key/digest/result/expiry/state/scope/owner/contract_version. |
| 09_DATA.md:2237–2250,2258–2261; CE-R1-19 | Exact null-safe unique index and scope XOR; claim semantic row before creating aggregate; same-key loser lock/re-read, no duplicate create. Saved result is serialized in winning TX, not reconstructed from new state. |
| DATA_DICTIONARY.csv:302–314,1261–1263; IP-idempotency-record.write.v1 | Actor/scope/child/version from trusted context. Digest excludes request ID, includes selectors/expected version. expires_at=first admission+604800s; never extend replay; unresolved/backup/privacy references can require longer retention. |
| INTERNAL_PROTOCOLS.json:2141–2163,2239–2256,2279–2295 | Actual validated safe child result, current authority/version/epoch checks at commit; stable lock order; no raw SECRET_INTAKE token/hash shortcut; missing authoritative source unavailable. |
| STATE_TRANSITIONS.csv:183; ST-182 | Durable ABSENT→COMMITTED, protected receipt/result, no payload disclosure. Transient claim is not a successful persisted outcome. |
| schemas/idempotency_record.entity.schema.json:192,603–649 | Nullable target, client_key max2048, state COMMITTED, tagged TENANT/GLOBAL_OWNER, contract_version currently const1, closed schema. Do not invent extra durable PENDING state. |
| 15_ACCEPTANCE.md:127,132,181; X-06/X-11/A-70 | CAS and replay compose; old result re-filtered after restore/privacy; crash after commit returns authorized saved receipt without another proof consume. |

## Dependency review of tasks2/3 and accepted DEV07

ROADMAP.md:22–23, docs/roadmap/TASKS.md:28–57: task3 depends on task2 and requires
commit/rollback/replay/audit foundation, not complete product handlers. DEV07
provides actual PostgresConnection, SQLx vendored driver, VerifyFull TLS, secret
resolution and verified schema observations. Its migration coordinator is NOT UOW.
At this base, postgres/mod.rs has connection/inspection/migration/startup only;
there is no product Registry, authenticated product context, idempotency storage
adapter or UnitOfWork. phase0 has operational tables, not application replay table.
Never alter phase0 or silently create idempotency tables on startup.

Accepted boundaries: connection.rs:96–110 owns/consumes raw connection; migration.rs
production apply_next returns AuthorityUnavailable; inspection.rs:94–96/160–162
returns DescriptorAuthorityUnavailable; startup.rs:187–224 completes read-only
checks and closes scope before DatabaseAuthorityUnavailable. Keep DEV07 fence,
original deadline, cleanup and column256/257 admission unchanged. No second
connection subsystem. S1 owns new UOW and common transaction lifecycle, S2 versions,
S4 audit obligations; their exact names must be fixed by Chief before source edits.

Missing prerequisites are explicit: real Registry-selected child, fresh product
actor/scope/capability/epoch/privacy authority, product schema release and DB source
admission. Production idempotency must fail closed; a stored receipt, user IDs,
bool authorized or test permit cannot fill these gaps. Isolated fixed-catalog
nonsecret fixtures can qualify SQL reservation/commit/replay with explicit fixture
provenance and no production authority claim. SECRET_INTAKE/bootstrap/OP special
flows are not implemented by ordinary replay; deny unsupported lanes before DB.

## Exact semantic/storage rules

TENANT carries nonempty tenant and NULL owner; GLOBAL_OWNER carries NULL tenant and
nonempty protected owner. Actor is verified internal actor, never caller UID.
Child/contract version come from selected direct-child descriptor, never CR17
request command string. Current schema supports version1; do not pretend arbitrary
versions are admitted, and keep version in the unique key even with one supported
version. Keys opaque/exact, not trimmed/case-folded. Scope IDs nonempty (<=128),
actual target nonempty (<=2048), absent-create SQL NULL. client_key schema permits
empty and max2048; child validation decides stricter bounds, no invented global
nonempty restriction. Restore/privacy fences must precede serving.

Unique exact tuple per D2 uses COALESCE nullable IDs/target to empty plus XOR and
nonempty-real-target constraints, so NULL does not bypass conflict. No random row
ID lock substitutes for semantic reservation. First claimant serializes before
aggregate creation; concurrent loser waits boundedly then re-reads or returns
retry/unavailable; no blind automatic mutation retry. Rollback releases claim and
all mutation/audit/result writes. Only successful COMMITTED receipt is durable.

Canonical digest is ordinary-lane SHA256 of validated nonsecret semantic request
including resolved selectors/target/expected version and child contract version,
excluding transport request ID. Exact canonical bytes/number interpretation must
be agreed with S1/S2, no float rounding of versions or caller-provided digest.
Changing expected version is payload conflict for same key, not replay. Null target
and actual target are distinct. Secret input cannot enter this unkeyed digest;
private custody keyed-MAC-before-replay is a separate absent prerequisite.

Expiry starts at first DB-authoritative admission time, not replay/commit retry;
7days=604800seconds. Expired key returns RetentionExpired (safe unavailable mapping)
and requires current read/new explicit intent; do not delete/reuse it automatically
or extend expiry. Longer record retention is not replay authorization. No purge
worker in DEV08. Privacy may suppress result fields or deny entirely; stored bytes
are never directly exposed. Deleted fields cannot be restored by cached receipt.
