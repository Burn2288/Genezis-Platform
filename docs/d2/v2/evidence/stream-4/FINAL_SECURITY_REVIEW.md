# Stage A reconciliation and current security review

Exact source S3 ef8e1648b8f384b1d2b71ccdde9e90635878f66b, read CE_R1_16_STAGE_A.md and full REVIEW plus changed §08–11, public/entity/writer/Registry schemas and literal assignments. Chief explicitly selected this single protocol under OWNER_DELEGATION. This report is the current assessment; older source-pinned evidence is history. Scope is a completed documentary reconciliation stage, no implementation/runtime/provider execution or global PASS.

## Selected protocol and closed integration differences

Canonical129 Registry children include CR-01.custody.intake.v1 SECRET_INTAKE and CR-01.custody.status.v1 NORMAL. The ordinary dispatcher never sees raw token; session/Origin/CSRF, binding.manage, strong proof, current resource control/epochs and applicable approval precede private adapter handling. No extra AD HTTP endpoint is current.

ONE application PostgreSQL transaction domain contains restricted custody_intake, sealed_credential, custody_receipt and custody_nonce_counter alongside admission MutationReceipt/proof/idempotency. T0 publishes encrypted PENDING_VALIDATION before getMe; proof really binds LOCAL_MUTATION once. Fenced worker resumes retained encrypted payload and original_request_id status after crash, constrained by attempts/deadline/current proof. T1 prepares fresh external reseal outside SQL, rechecks current authority and atomically publishes VERIFIED/STAGED/ISSUED. Stage/rotate accepts custody_receipt_id. Safe status is separate from current receipt eligibility and never grants renewed use.

Prior separate dynamic payload DB, post-getMe sealing, PROCESS_LOST/new-intake requirement, SEALED intake projection, attach/GC protocol and three competing schemas are removed from current normative S4. BYOB_INVENTORY/BYOB_STORAGE map CustodyIntakeAdmission→custody_intake, CustodyObject→sealed_credential, CustodyReceipt→custody_receipt and old nonce bookkeeping→custody_nonce_counter local projection plus external reservation. Canonical fields/schema/writer pointers are pinned to exact S3, not duplicated as invented tables.

Independently current CUSTODY-LEDGER-1, ExternalNonceReservation and WrappedKeyMaterial stay outside application snapshot SQL. Custodian alone holds PRODUCT_DEK; mounted KEK WRAP_ONLY never encrypts token. Local next_counter is allocation_highwatermark projection, not nonce authority. Literal S3 IP nonce/credential assignments now reference external ReserveNonce/Encrypt/Seal and current head/generation. Burned allocations survive SQL failure; restore fails closed before resolution. No new concrete blocker found in this bounded Stage-A nonce/proof/status review; Stage B remains necessary.

CE-R1-CUSTODY-01 at5ab1c8abdded9347c9df9afc81d1693b2ea48848: intake/candidate validity<=300s from T0; receipt expiry=min(publication+300s,intake expiry). Unused/failed/revoked live candidate ciphertext is purged after the earlier terminal invalidation or candidate expiry, scan interval<=60s, batch<=256; hard expiry purge deadline<=created_at+360s. ACTIVE is excluded. A missed deadline is a reportable privacy/operations breach and never authorizes secret use. Nonsecret tombstones37d+ and encrypted backups30d remain separate; current restore/key/revocation denial prevents resurrection. External nonce/key metadata retains its own reference/backup horizon. This replaces rejected24h candidate retention.

## SEC08 release/installation provenance

Existing file SHA256 plus config/deployment permit did not explicitly prove approved release origin or exact migration target. RELEASE_TRUST.md and release-authorization.schema.json now define detached Ed25519 ReleaseAuthorization from explicitly installed current ReleaseSigner trust, bound to manifest JCS digest, source commit/tree, deployment/channel, full ordered migration plan/from/target and phase0 checksum. Trusted verifier precedes candidate binary/SQL execution. Bundle-supplied keys/self-signed roots cannot establish authority.

Separate signed InstallationPermit binds config plus that exact release authorization/manifest/source/plan/target/phase0. InstallationPermitConsumption persists equality tuple. Every install/migrate/serve admission takes explicit authorization/trust inputs; migration still requires installation or OP maintenance authority. Completed replay after permit expiry reads original receipt only; unfinished writes remain closed. Substituting target/SQL/manifest and recomputing untrusted hashes never grants approval. New schemas validate bounded shape only; real signing/provisioning/current key provenance remains deployment input and NOT_RUN. No release is actually signed or installed by this stage.

## Remaining findings on exact ef8e164

| Finding | Current disposition |
| --- | --- |
| S4-07595-01 precharge writer | OPEN P1. Literal compute_units completed measured cost and compute_debited=min(measured,remaining) remain, despite correct CE prose. |
| S4-07595-02 zero-budget receipt | OPEN P1. Full zero-charge/no-reservation EvaluationCommit still rejects null reservation_id. |
| S4-07595-03 protection/newcomer store | OPEN P1. Generation/coverage/counters/fact/control physical mapping remains incomplete. |
| S4-7ACB-NOTICE-01 | OPEN P2. §10 states rolling24h, but literal FLOOD store/writer still admits UTC-date claims; midnight rows do not enforce rolling eligibility. Reminder is separately corrected. |
| Scope domains / retry / invited first factor | Previously closed documentary findings remain closed on this slice. |
| Stage B | Full129 actor/public/state/entity fixture/ref regeneration and cross-stream independent acceptance still pending. No product runtime claim. |

RULES_DELTA includes14 full synthetic instances rerun against exact ef8 schemas and literal writer evidence. Schema representability does not repair source assignment or execution.

## Own six packages and checks

D2R1-S4-01 auth/custody: Stage-A mapping reconciled, exhaustive Stage B pending. S4-02 anti-flood: own specification current, physical protection/rolling-notice gaps remain. S4-03 evaluator: authored protocol, two P1 literal integration gaps remain. S4-04 security/storage: bounded current review completed with known findings. S4-05 build/config: selected topology and SEC08 origin binding specified, independent cleanroom validation pending. S4-06 operations: retry propagation closed, retention/external restore contract reconciled, live recovery NOT_RUN.

Reproduced S3 bounded checker:13 schema metadata,209 refs,12 inline examples,2 Registry descriptors and unsafe-lane negatives,2 token bounds,86 field pointers,19 transition joins and8 IP refs,129 operations; zero errors. Four BYOB record field sets and CAP129 match exact S3. Own schema metadata, config/retry and release shape negatives checked. These checks are documentary, not Stage B/full product execution. CUSTODY_SCHEMA_CHECK records exact scope.

Changed payload contains public source IDs, policy constants and synthetic shapes. Credential/private-key/token/contact pattern and content review identifies no actual secrets or PII; no replacement required. Manifest binds final bytes/SHA256 and excludes itself, exact Git tree compared before publication. Children /root/auth,/root/ops,/root/rules completed scoped work; no additional children. No product code, main merge, provider request or deployment.

Current narrow synchronization follows chief CE-R1-CUSTODY-01 5ab1c8abdded9347c9df9afc81d1693b2ea48848. SEC08 is a newly specified contract awaiting independent S1/S5 review; no independent PASS claimed. Three P1/FLOOD dispositions above remain pinned to ef8e164 only. Final peer review waits for the new S3 correction SHA.
