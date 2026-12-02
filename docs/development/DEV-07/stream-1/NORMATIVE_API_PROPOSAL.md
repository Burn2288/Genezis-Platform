# S1 DEV07 initial readback / pending Chief seam approval

Bootstrap9b28081d079f35c0a49e6b7b7826e5bc01f17e94 descends from accepted main06dd02ce55f27cd5c202ab285d6942adb286bc2a. No production edits. Frozen D2 remains unchanged. This document proposes Rust seams, not a new configuration schema or authority contract.

## Normative inventory

- BUILD_RUN_CONFIG §1: PostgreSQL16.8, edition2024, Rust/Cargo1.85.0, sqlx0.8.3(runtime-tokio-rustls,postgres,migrate), rustls0.23.23, Tokio1.43.0. §2: dynamic query API, compile without DB. §3/4: release precedes secret resolution then TLS DB connection; no env DSN/config override; typed database_ref resolved through existing service resolver. §9 and OPERATIONAL_STORAGE: no implicit installer/migration/READY.
- OPERATIONAL_STORAGE DB source contract (lines105–111): separate installer/maintenance/runtime refs; signed source descriptor binds deployment, instance, database name, credential ref/profile/expiry; compare pinned TLS identity and deployment marker before writes. Installer/maintenance grants do not follow from connection success. Missing descriptor/current authority cannot become positive admission.
- RELEASE_TRUST: use actual verified release/deployment selection; no second verifier or self-selected trust.
- operational-records.schema.json contains DB descriptor shape. S2 owns identity/privilege observations and physical phase0. S3 owns migration/transaction implementation; S4 owns existing lifecycle integration. S1 does not invent a signed-descriptor validator or raw write authority.
- Existing lock has72 packages, no SQLx/rustls/Tokio. Existing serde/url/sha2/SecretValue remain reused. Exact current manifests/lock and normative input SHA256 are in INVENTORY.json.

## Proposed Rust API (confirm before implementation)

```rust
// runtime::postgres re-exports; all fields private, redacted Debug, no Serialize/Display.
pub struct PrimaryTarget { /* independently selected host, port, database */ }
impl PrimaryTarget {
    pub fn new(host: &str, port: u16, database: &str) -> Result<Self, DbError>;
}
pub struct TlsPolicy { /* verify-full, independently provisioned pinned CA bytes */ }
impl TlsPolicy {
    pub fn verify_full(ca_pem: &[u8]) -> Result<Self, DbError>;
}
pub struct ConnectionParameters { /* private PgConnectOptions, no DSN escape */ }
impl ConnectionParameters {
    pub fn from_resolved(
        credential: &SecretValue, target: &PrimaryTarget, tls: &TlsPolicy,
    ) -> Result<Self, DbError>;
}
pub struct PostgresConnection { /* private Option<PgConnection> */ }
impl PostgresConnection {
    pub async fn connect(parameters: ConnectionParameters) -> Result<Self, DbError>;
    pub async fn close(self) -> Result<(), DbError>;
    pub(crate) fn connection_mut(&mut self) -> Result<&mut sqlx::PgConnection, DbError>;
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DbError {
    InvalidParameters, InvalidCredential, InvalidTrust,
    ConnectionFailed, Timeout, Closed, QueryFailed,
}
```

S2/S3 borrow the crate-internal PgConnection for narrowly owned read-only inspection / restricted transactional coordination. No public raw pool/connection/query escape; any public read-only wrapper should be the typed S2 inspection result/functions, not generic SQL strings advertised as read-only. Proposed S2 signature can accept `&mut PostgresConnection` and return its own typed observations. S3 likewise owns restricted transaction API and no positive authority bool. Tell S1 if an additional bounded connection liveness/read-only accessor is essential; do not expose generic SQL as authority.

S4 passes an already resolved `&SecretValue` belonging to Field::DatabaseRef after matching release/deployment and preserving SecretPort pinned-root/retired history. S1 calls only `SecretValue::expose` for parsing, never SecretResolver and never a second file read. PgConnectOptions necessarily retains secret material for handshake internally; S1 representation remains private/redacted, never invokes driver Debug/log formatting. No raw password enters StaticConfig.

## DSN and TLS policy proposal

Accept only a constrained PostgreSQL URL credential, with explicit username/password, one TCP host, explicit database and normalized port. Compare host/port/database to independently supplied PrimaryTarget before network access. Reject Unix sockets, empty/multiple hosts, alternate URL schemes, fragments and **all URL query options** initially, rather than delegating libpq/SQLx environment semantics or allowing sslmode/sslrootcert/sslcert/sslkey/options overrides. Percent-encoded decoded host/path/control corner cases get explicit negative tests. Do not copy options from an untrusted PgConnectOptions::from_str wholesale: construct options from validated fields, set PgSslMode::VerifyFull and pinned CA bytes explicitly, disable statement logging and set bounded connection timeout. No plaintext TLS variant or synthetic production bypass is proposed. All S5 positives use real TLS.

PrimaryTarget and CA provisioning are connection policy inputs, **not** VerifiedDbDescriptor/identity/installation authority. Need Chief confirmation of their source at S4 boundary: approved protected provisioning/descriptor port is unavailable => production admission stays closed, while explicit synthetic isolated harness supplies these inputs for actual driver tests. New JSON fields or trusting DSN-selected CA are forbidden. A dedicated synthetic CA plus hostname verification exercises pinned TLS server identity; exact database_instance_id/deployment marker checks remain S2. If the intended pin is a leaf/SPKI digest beyond CA+name, agree its transport/API before implementation; do not pretend SQLx verify-full alone attests a signed DB instance descriptor.

## Dependencies and lifecycle

Proposed exact pins: sqlx=0.8.3 with default-features=false and only runtime-tokio-rustls/postgres/migrate; rustls=0.23.23 with minimal compatible provider selection; tokio=1.43.0 features rt-multi-thread/macros/time (signal only if an actual owned caller requires it). SQLx features and rustls provider transitive choices must be confirmed from real resolution; no claim that proposed choices already compile. Preserve all prior external version/source/checksum records unless a specific resolver incompatibility requires an explicit disposition. Record new MSRVs and duplicates; run actual1.85 metadata/check. No new DB driver or schema macro/build-time DB query.

Connect is one owned connection, no pool. An outer tokio timeout bounds connect/handshake; safe DbError drops SQLx error text/source. Close consumes the wrapper; drop remains driver's fallback. Query/privilege/migration failures stay fixed diagnostics in their owner's layer, never DSN or database server-provided error messages. Observations never imply application READY.

## Acceptance fixture plan and environment

Targeted parser negatives: sslmode=disable/prefer/allow, sslrootcert/key/options injection, no host, Unix path, percent-encoded host/slashes/control, multi-host, wrong database/port, wrong scheme, redacted Debug/errors. Source-level API/compile tests cannot substitute for TLS/DB behavior.

S5 real PostgreSQL16.8 TLS fixtures: matching dedicated CA+server name and role credential succeeds; wrong password, unavailable TCP target, wrong CA, wrong server name, expired cert, server without TLS fail; explicit close observed. No localhost plaintext exception. Inspect startup stream's no secret reread and no release bypass separately after integration. Exact cert/image/source inputs and safe logs recorded by S5; no credential bytes/hashes in evidence.

Local observations: Rust1.85.0 and Docker29.9.2 client/daemon available. No PostgreSQL execution or dependency mutation yet. SQLx/MSRV/TLS tests NOT_RUN pending shared seam approval.

## Progress/readback

S1 initial deliverable is this normative/API/design inventory only. Proposed S1 weights for subsequent tracking:20% approved normative/API readback,20% pins/locked1.85 graph,35% connection/TLS/lifecycle implementation,25% targeted verification/handoff. This document alone does not close the approval-dependent20%. Current S1=0% until Chief confirms seam; baseline observations are factual completed checks. Overall DEV07 and S2–S5 percentages remain Chief-owned, not inferred here.

Requests for Chief seam confirmation: (1) exact types/signatures above and S2/S3 mutable internal borrow; (2) independent PrimaryTarget + pinned CA input origin in S4, with unimplemented descriptor admission closed; (3) reject all DSN query options and require real TLS even synthetic; (4) CA+DNS pin versus additional leaf/SPKI policy. No production file is edited before that confirmation.
