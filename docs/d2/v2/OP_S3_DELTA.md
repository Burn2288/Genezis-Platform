# Exact S3 delta — OP-ENTRY-V1 and accepted custody continuation

Authority is the chief's explicit assignment under OWNER_DELEGATION; author Stream4 personally. Baseline is S3 8b10f93e7a70821935ba14e14ba66d98f5b1431d. This file supplies an agreed design/DTO/producer mapping for canonical integration; S4 does not edit S3-owned §08–11/catalog/data/state files. No additional owner choice is left for OP-ENTRY-01. Actual deployment trust/people/provider remain validated inputs, no live setup claimed.

## Public Registry additions:129+10=139

All ten exact descriptors, capabilities, handlers and request/result/error pointers are OP_CONTRACTS.json; each validates against op-registry-descriptor.schema.json. Request/result types are op-security.schema.json. There is no wildcard OP handler, free command registration or tenant-scope widening. Manifest2 adds IDs, not105 accepted features.

| Child | Exact schema definitions prefix | Admission/producer |
| --- | --- | --- |
| CR-02.op.challenge.begin.v1 | OpChallengeBegin | LOGIN quota/roster/provider selection without existing local OP; STEP_UP current OpSession and exact binding. COORD-op.challenge.v1→OpChallenge/OpAuthRequest. |
| CR-02.op.session.establish.v1 | OpSessionEstablish | OpInit handle + private registered provider assertion fetch/verification; COORD-op.login.v1 atomically principal/factor/session/assertion replay/receipt/challenge consume. |
| CR-02.op.session.read.v1 | OpSessionRead | Own current private OP session; safe principal/factor/session/eligible-role/own-session summaries, never provider subject/hash/token. |
| CR-02.op.session.revoke.v1 | OpSessionRevoke | Own current session/principal; revoke selected own session and descendants, no lost-factor prerequisite. |
| CR-14.op.proof.establish.v1 | OpProofEstablish | Current OP session+step-up initiator+fresh provider FIDO2 receipt; consume challenge to exact ACTIVE OpProof. |
| CR-14.op.case.open.v1 | OpCaseOpen | Eligible requester, no prior JIT; creates immutable deployment target/actions OPEN case, not execution. |
| CR-14.op.jit.request.v1 | OpJitRequest | Own case/actions + fresh exact OpProof; REQUESTED grant and real LOCAL_MUTATION bind. |
| CR-14.op.jit.decide.v1 | OpJitDecide | Different current AUTHORIZER, requested actions subset of approvable set, fresh decision proof; OpApproval and ACTIVE/REJECTED grant in one UOW. |
| CR-14.op.jit.read.v1 | OpJitRead | Own requester or authorized independent approver; safe current case/grant/receipt page, no secret/SQL body. |
| CR-14.op.jit.revoke.v1 | OpJitRevoke | Self close under current own session, or independent authorized fresh revoke proof for another principal; no role/TTL renewal. |

Extend the Registry descriptor union with exactly these OP_AUTH descriptors and their closed op_auth_policy. The source of actual command/version remains trusted Registry selection (CE19), never client body. OP transport is POST /v2/op/contracts/{exact child} on separate op_public_origin, scope OpScope OP_DEPLOYMENT. Do not add OP_DEPLOYMENT to generic tenant/GLOBAL_OWNER AuthorityScope or enable OP_AUTH on other children. The handler sees verified OpInternalContext after private header/receipt handling; no raw OP secret/provider assertion in normal logging or DTO dispatch.

## Exact storage/writer/state source

OP_INVENTORY enumerates every new local/external/transient record, fields/bounds and immutable N/A or transition graph. OP_INTERNAL_PORTS gives fixed callers and closed WriteRequest/WriteResult/OpError. OP_STORAGE supplies design DDL, PK/UNIQUE/FK and same-PG UOW. External roots/head/revisions are not product tables and are never restored from product backup.

Core mappings: external issuer+opaque subject+current roster→OpPrincipal unique(deployment,issuer,subject); verified allowed FIDO2 fingerprint/credential epoch→OpFactor; OpChallenge+verified assertion replay ID→OpSession or OpProof. All real credentials/roles are current signed deployment inputs, not client role claims. OpSession/JIT/approval/proof preserve identity/role/provider-key/auth-generation snapshots. No row is inserted into tenant InternalIdentity/Session/CapabilityGrant as an implicit OP alias.

OpProof local binding is one immutable OpMutationReceipt (UNBOUND→LOCAL_MUTATION); terminal expiry/revoke preserves it. OpCase is a new deployment control record, not a fake tenant OperatorCase. OpJit/OpApproval are separate deployment records; old tenant JIT grants cannot authorize ConfigMigrate. OpExecutionReceipt is terminal immutable same-transaction SQL/proof/migration receipt. The native auth-fd codec and actual target digest are explicit; bearer IDs alone are not accepted.

Existing tenant-targeted CR-14.assurance.jit.request/close/decide/revoke retain their current tenant/resource scope DTOs. Their separate OP actor predicate must now resolve the imported OpPrincipal/OpFactor/OpSession namespace, never tenant login/bootstrap. Their operator_identity_id references that principal, current case assignment/allowed action-resource subset still comes from the actual MOD07 OperatorCase/policy producer; absent assignment denies. OP proof adapter is per descriptor: it binds the actual tenant-case target/version/scope/request digest and current OP session, rather than widening a deployment JIT or treating a tenant StepUpProof as OP. New deployment OpCase paths do not create tenant consent or tenant-content capability. Existing trusted MOD06→MOD07 case producer remains explicit; no public owner/operator string creates it. The first ConfigMigrate trace uses only the fully specified new deployment family.

## Private issuer and host ports

Provider ports idp.op.request.register/status/assertion.fetch.v1 and assertion.issue producer are specified in OP_SECURITY with closed request/result/receipt schemas, fixed mTLS/client/broker/issuer trust, nonce/audience/RP/UV/subject/epoch checks and digest-preserving replay. op.trust.import.v1 and op.authority.advance.v1 have closed types and current external pin/head CAS; OpTrustAuthority is not InstallationIssuer. Native login/proof/FD formatting and op serve are named CLI adapters; installed verifier/release authority and temporary maintenance DB permissions remain independent.

Use new schema op_auth_schema_version1 before enabling op serve. Product maintenance cannot ALTER op_private; OP-only process stays available during product drain. Every APPLY_STEP requires fresh exact current OpAuthFdEnvelope/proof and current independent case/JIT/approval; no stopped tenant process is assumed to issue it. Revoke/expiry/current head loss stops new work, completed SQL remains history. Future implementation must reject unrecognized actor realm, origin and unsupported policy before touching DDL.

## CE20 join confirmed on8b10f93

The exact eight S4 definitions imported by S3 are CustodyPrepareConfirmRequest/Result, CustodyVerifiedPrepareRequest/Result/Error, GetMeVerificationAttestation, PrepareCase and PreparePhase. They are unchanged in this OP delta; no parallel version is introduced.

T0 persists prepare_ref and real intake MutationReceipt before MOD03_PUBLICATION_CONFIRM calls custody.prepare.publish.confirm.v1 T0_PARENT. Current parent PUBLISHED gates getMe. MOD03_GETME_VERIFIER signs one safe full attestation; its full closed body is CAS-persisted in custody_intake.verification_attestation BEFORE external immutable append. MOD03_VERIFIED_CONTINUATION calls custody.prepare.verified.admit.v1 with that exact ref/current parent/T0 receipt/current service context. One parent has one phase, same credential ID/version2 and canonical payload. verified_phase_ref is CAS-persisted BEFORE ReserveNonce/Encrypt/Seal. T1 uses SERVICE_POLICY.source_operation_ref=phase_ref, new nonce and verified-bot AAD; local VERIFIED/STAGED/ISSUED publication never reconsumes proof. After commit, T1_VERIFIED_PHASE confirmation binds actual custody_receipt.id. Until confirmation, receipt_usable=false and EXTERNAL_CONFIRMATION_PENDING. Lost acknowledgments reuse persisted references; no tuple lookup, new attestation, version3 fallback or duplicate SQL/publication.

CREATE absent-binding branch uses prospective initial binding epoch1 only with expected absent version1 and server target/control discriminator. The proof snapshot remainsNULL where genuinely inapplicable; existing target uses its locked actual epoch. Never-active candidate retention is300s/60s/hard360 from T0. Formerly ACTIVE revoke uses revoked_at+60s, not an impossible old creation deadline; tombstones37d+/backup30d/current external denial remain separate. These exact source changes close previous retention and PREPARE-T1 documentary gaps, not runtime verification.


## OP-RECOVERY-01 exact additional integration delta

S1 a02373d accepts the healthy-primary OP-entry producer chain and identifies missing primary as the remaining real witness. Preserve the ten normal OP descriptors; cold recovery adds no product Registry route or generic OP role. Import COLD_RESTORE.md, COLD_RESTORE_STORAGE/INVENTORY/PORTS, cold-restore schema and COLD_RESTORE_CHECK/VECTORS as the separate COLD_RESTORE realm. All cold durable authorization/receipts/progress live in independent custody DB; first provider proof and two-person cold lease never read lost op_private. Profile/policy are threshold-signed and anchored to current same OP pin/head, with explicit cold eligibility, independent provider client, backup/release/config/slot/host permission binding.

Exact source changes required: normal startup/worker/OP readiness checks current external RecoveryControl and target current-generation RecoveryReadyAck, refusing RESTORE_LOCKED/REOPEN_PENDING or missing/stale evidence. Current cold lease issuance/finalize/denial update OpAuthorityHead.auth_generation and RecoveryControl in the same independent custody SQL domain. Restoration never rewinds key/nonce/privacy authority or replays restored sessions/effects. No primary grant/StepUpProof/JIT row can impersonate RecoveryProof/Lease. Existing tenant/public actor checks remain separate.

Fixed cold ports enumerate closed DTOs/guards/callers/transport, and external inventory enumerates16 record/input/evidence types with keys/CAS/lifecycles. Bounded progress uses900s explicitly approved leases, fresh two-person120s proofs on each resume,60s64MiB units, durable intent/target marker/UNKNOWN reconciliation and monotonically fenced host actor. Cold signed backup schema must equal restore target; upgrades only after fresh normal OP entry. REOPEN_PENDING plus signed target final-generation/privacy/consumer/OP-invalidation/UNKNOWN acknowledgment gates final NORMAL. The separate launch authority/provider rights still gate effects. See exact schema rather than adding a string emergency bypass.

Release manifest adds recovery_schema_version1; deployment config adds strict recovery_profile_ref/recovery_policy_ref. Those refs are also provisioned independently for recovery serve when primary/config are lost. S1 build/release integration and S3 canonical readiness/authority tables/ports must bind these exact inputs. D2 does not install the schema or execute restore. RPO24h/rolling30d/RTO4 working hours unchanged; measured breaches remain incidents. Independent review and target SQL/crypto/runtime verification remain pending.
