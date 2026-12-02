# S5 — disposable real PostgreSQL A–R plan

All rows remain NOT_RUN until bound to exact source and actual execution.
Normative inputs are NORMATIVE_INVENTORY.json,DEV07 ENGINEER_PROMPT and the
confirmed APIs, never substitute D2 contracts. This plan has no arbitrary quota.

## Disposable topology and private material

- Pin the actual linux/amd64 PostgreSQL16.8 digest in environment/RESULT.json;
  verify actual `SHOW server_version_num=160008`,postgres/psql versions and image
  IDs at run time, with an explicit mismatch failure. No latest-tag fallback.
- One labelled,run-unique,internal Docker network with PG server and native Rust
  qualification process; no exposed/public port, internet or production DB.
  PG host alias is fixed within that private network and present in certificate
  SAN. Every caller uses actual PG16.8 for SQL/privilege/lock/transaction semantics.
- Generate fresh random role passwords,server/CA private keys and DSNs in private
  temporary directories/volumes only. Input scripts contain generation logic,
  never literal reusable credentials. `POSTGRES_PASSWORD_FILE`/private mounted
  config/stdin are paths/input channels; never a password in argv/environment,
  Docker inspect output,checked-in fixture,log or evidence hash.
- Dedicated CA,valid matching server certificate,wrong CA,wrong SAN,expired server
  certificate and TLS-disabled server fixtures. No verify-ca/prefer/plaintext
  positive workaround. Public CA/server certificates may be explicit allowlist
  entries; private key/CSR/signing material/password/DSN/pgpass files never are.
- Provision roles/database/grants through an explicitly privileged **test setup**
  operator. Product connections use separate constrained runtime/maintenance/
  phase0 roles with SCRAM credentials and real TLS; no trust authentication.
  Public policy inputs are connection observations,not signed descriptor grants.
- Resolved credential file stays real UID10001/0600 under an immutable readonly
  SecretResolver root; no SecretValue public constructor or cfg(test)fake port.
  Installed startup fixtures retain accepted protected context/release signing
  and actual UTC. Test fixture signing is private; source only has generators.
- PG writes go only to disposable data volume. Test executable and all source/
  trust/config inputs readonly. Test evidence is separate. No SQL DDL reaches an
  actual production authority path; phase0/test transactions are labelled harness.

## Requirement families and actual observations

|Group|Normative source|Real fixture/actions|Expected observable result|
|---|---|---|---|
|A|BUILD_RUN_CONFIG §§1/2;DEV07 §12|Exact pins/features/MSRV and clean locked release build; actual default+feature inventory|1.85/2024 pinned graph,all discovered required tests executed; no compile-time DB dependency|
|B|BUILD_RUN_CONFIG §§3/4|Real resolver credential→approved target+CA→S1 TCP/TLS connection,SELECT through typed S2 observation,close|Connection succeeds; no DSN/credential representation emitted; close releases session|
|C|BUILD_RUN_CONFIG §3;S1 approved seam|Stopped DB,wrong password,wrong host/port/database,closed connection|Safe fixed errors and bounded failure; no later startup stage/implicit fallback|
|D|OPERATIONAL_STORAGE DB source;S1 approved seam|Matching CA+SAN positive;wrong CA/SAN,expired cert,TLS-disabled server,DSN option injection|Verify-full only; denied trust/downgrade; CA+DNS is not leaf/SPKI/signed descriptor attestation|
|E|OPERATIONAL_STORAGE exact profiles|Actual rolsuper/rolbypassrls,role memberships,effective schema/database/table privileges;restricted runtime vs installer/maintenance;escalated inherited grants|Reject excessive rights;profiles remain observations,never write/admission authority|
|F|RELEASE_TRUST exact digest;OPERATIONAL_STORAGE phase0|Hash actual migrations/phase0.sql;compare installed release manifest;mutate SQL bytes without changing manifest|Exact checksum binding;tamper rejected;no selfchecksum/no ninth table|
|G|OPERATIONAL_STORAGE initial DDL|Explicit test transaction executes exact physical phase0 artifact;catalog inventories normalized column/type/constraint metadata|Exactly8 named operational tables and required schema,not product/OP/cold tables;not an installation PASS|
|H|OPERATIONAL_STORAGE DDL;operational schema|Valid records then duplicate PK/UNIQUE,missing FK,invalid CHECK fields;inject a failing statement in phase0 transaction|Real PG rejects constraints;transaction rollback leaves no partially created8table set. Boundary-only ID/hex checks stay repository checks|
|I|BUILD_RUN_CONFIG §6|Empty DB,phase0-only ledger0,APPLIED prefix within/below/above positive release range|Observe0 as uninstalled/incompatible for serve;inclusive bounds valid observations;no READY even with compatible version|
|J|BUILD_RUN_CONFIG §6;SchemaMigration|Real rows:contiguous prefix,gap,unknown step,checksum drift,malformed metadata;duplicate-version corruption only in labelled malformed fixture schema|Deterministic denial;PK duplicate insertion rejection and malformed DB detection separately evidenced|
|K|BUILD_RUN_CONFIG §6|IN_PROGRESS with lock,without lock,contradictory APPLIED/finish state;stale timestamp fixtures|Startup blocks;unfinished without matching lock requires inspection,never guessed completion or invented stale-age threshold|
|L|BUILD_RUN_CONFIG §6|Two actual connections;hold deployment+lane lock,measure wait;separate deployment noncontention;release/close then reacquire|Configured30s timeout and safe conflict;real elapsed interval/evidence,no test clock/shortened timeout;no leaked lock|
|M|BUILD_RUN_CONFIG §6;OP_SECURITY UOW|Call S3 explicit isolated executor with verified/validated fixture bytes;commit SQL+success ledger;inject SQL error midway|DDL+APPLIED completion commit atomically;error restores prior schema/ledger through independent psql reads;no production permit/proof implied|
|N|BUILD_RUN_CONFIG §6|Nontransactional fixture through S3 executor and default production write entry|Reject before migration SQL;default writes remain authority-unavailable,not bool-enabled|
|O|BUILD_RUN_CONFIG §3;accepted A201/A202|Actual installed release/deployment/resolver→S4 DB/TLS→ledger/prerequisites,unavailable DB/incompatible schema/in-progress|Order is observable;secret mismatch and pinned root histories preserved;later authority remains unavailable|
|P|BUILD_RUN_CONFIG §§3/6/9;DEV07 exclusions|Count catalog/ledger before/after failed or compatible startup;observe listener/socket attempts and return status|No implicit migration,CAS/audit bypass,Registry/module/listener activation or READY/application admission|
|Q|BUILD_RUN_CONFIG §4;accepted privacy contract|Memory-only random credential deny patterns;URL/escaped forms;SQLx failures including server-supplied diagnostic sentinel;guard self-tests|No raw DSN/password/private key/sensitive DB message published or hashed;safe code/predicate evidence only;unsafe child output blocked|
|R|DEV07 §12;accepted DEV01–06|Full frozen-source wrapper after Chief X7;actual raw names/multiplicity and isolated/legacy traces|All257 accepted ordinary,5 isolated names/17 executions,35+14rows,89/9/31 and66/35/151/12/86/106/49 retained;no expected result changed|

Expected typed error codes are finalized against owners' approved enums, not
invented now. Each concrete executable row will carry Requirement ID,norm,scope,
expected/actual,exit,status,evidence path,source commit/tree and imitations.
Missing required API/server/lock capability is BLOCKED/NOT_RUN,not PASS.

## Independent observations, privacy and disposal

psql is an independent fixture operator/postcondition observer,not a replacement
for S1/S2/S3/S4 implementation. Real SQL transaction tests call the actual S3
restricted executor; actual startup tests call S4's production composition.

No verbose SQLx error Debug/source/query/DSN interpolation. Native assertions
compare safe enums/predicates only. Child streams are captured and checked in
memory before any persistence or hashing. Match raw and encoded private values;
never publish their hashes. PG server raw logs may contain hostile query/error
payloads and are private staging unless separately proved safe/allowlisted.
Only whitelisted safe command/status/catalog rows,redacted fixed codes,versions,
public certs,metadata and source/tool artifact hashes enter evidence. Guard
rejection is a failure/explicit blocked publication,never sanitized fake raw PASS.

Use try/finally around every resource allocation. Label/network/volume/container
names include a private run UUID. Track every allocation;on success,failure or
timeout stop/remove only owned containers,remove named data/evidence/private
volumes/network,delete host private staging and verify every resource is absent.
Cleanup command exits/raw safe output and zero-owned-resource check are required
artifacts. A cleanup failure blocks final success;no broad docker prune or foreign
container/volume deletion. Check native runtime lock/session close separately.
