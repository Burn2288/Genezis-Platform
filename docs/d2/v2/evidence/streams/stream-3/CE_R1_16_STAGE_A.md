# CE-R1-16 stage A — custody producer specification

Authority is chief acceptance under OWNER_DELEGATION. Source S2 is 2a81dbc0646182ad1cc8b0e25cb61e8d1942b041, CE_R1_16_CUSTODY_INTAKE.md. S4 sources read are initial55465ba046e4d3fced2f3de985235f7ca2411fa5 BUILD_RUN_CONFIG and fresh6d2d6ad60631ff7bc96a93e3e0f53b43e4bebbae BYOB_CUSTODY, BYOB_STORAGE, BUILD_RUN_CONFIG and OPERATIONAL_STORAGE. Baseline S3 is 7acb11f7b73805eaa06f368495461db70f12c4cb.

Two canonical public IDs are CR-01.custody.intake.v1 and CR-01.custody.status.v1. They close the producer gap for FC-BYOB-CUSTODY within the accepted105-feature scope. Public operation count becomes129. This does not add a separate adapter endpoint.

The intake descriptor selects SECRET_INTAKE at common Registry admission. Only the trusted parser/custody adapter sees the bounded token body. The ordinary handler receives a server-created sealed reference. Safe status read and binding stage/rotate never accept the token. getMe proves bot identity only, outside SQL, and performs no Telegram mutation.

The selected recovery protocol commits an admitted intake and encrypted pending credential before provider I/O. A fenced worker validates/revalidates that same ciphertext. Verification atomically publishes one scoped receipt. Status can find the original outcome by caller-scoped intent/idempotency identity after a lost response, without re-entering a token. Stage/rotate consume the exact receipt by CAS with current authority/epochs. Local credential rotation is distinct from remote token revocation and any ambiguous Telegram mutation.

The four new records are custody_intake, sealed_credential, custody_receipt and custody_nonce_counter. The dictionary becomes94 entities/1204 fields. Public operation count and dictionary counts are declarations, not full-fixture validation outcomes.

Stage A changes canonical contracts, schemas, data declarations, writer protocols, state declarations and Telegram boundary text only. Stage B must regenerate full actor/public/state/entity fixtures, reconcile all references and inventory counts, run the complete validators and replay negative concurrency/security vectors. Earlier validation reports and package-wide manifests are baseline evidence, not verification of this delta. No runtime/provider call, product handler, deployment or main merge is performed. No global READY/PASS is assigned.

S2 integration must map guided intake/status and safe receipt to its UI/API capability matrix. S4 must review and publish its owned dynamic encryption/MAC/nonce lifecycle, admission/logging/build-ingress delta and retention/restore gates against this published S3 commit. Existing read-only mounted deployment-key resolution is not a dynamic credential writer.

## Exact fresh S4 integration delta

S4 6d2d6ad is a concurrent proposed custody interface, not an already integrated copy of this S3 protocol. Chief selected canonical Registry children; S4 AD-BYOB-CUSTODY-1 POST/GET route inventory must be replaced by these two registered child transports, not enabled alongside them. S3 uses one PostgreSQL transaction boundary with restricted private custody tables for encrypted token payload plus domain metadata; independent cryptographic key/nonce/revocation journal remains external under CUSTODY-LEDGER-1. No cross-database SQL transaction or FK is claimed. S4 instead proposes a separate dynamic payload DB with attachment reconciliation. That topology is not adopted implicitly by this commit and requires explicit integrated selection before implementation.

S3 retains admitted encrypted PENDING_VALIDATION payload for bounded read-only getMe recovery and projects VERIFIED; S4 seals only after getMe, uses PROCESS_LOST/new intake after crash and projects SEALED. S3's four exact records and states supersede neither S4's three record schemas nor its physical inventory until an exact mapping/revision is published. S3 unused-payload purge24h versus S4 orphan300s+scan60s also needs one agreed lifecycle. These are open S3/S4 integration differences, not fixture-only work. Current external nonce/key-generation/restore authority is mandatory in either topology. Global readiness and implementation admission remain closed pending this reconciliation.

## Bounded validation and publication review

The reproducible checks/check_ce16_stage_a.py validates changed JSON/schema metadata and local refs, four operations'12 inline request/result/error examples, both Registry descriptors and two unsafe-lane negatives, Unicode/257-length token negatives,86 new field pointers,19 transition/event joins and8 writer schema references. Actual results are CE_R1_16_STAGE_A_CHECKS.json. This is narrower than the full stage-B fixture harness.

Authors and independent reviewer read the changed protocol/model. Parent inspected the final payload and scanned for bounded private-key/GitHub/Telegram credential patterns with zero matches. Examples contain synthetic IDs and the explicit ASCII-only dummy marker; no real token, person or deployment facts are supplied. This scan is not a universal secret/PII detector. All four existing assigned child turns completed. Publication payload hashes cover this delta only in CE_R1_16_STAGE_A_MANIFEST.json; the older MANIFEST.json remains labelled baseline evidence.
