# D2-R1 build delta

A09/A10 · Stream 4. Выбран единый профиль OPS-DAILY-UTC-1 по рабочему решению главного инженера под OWNER_DELEGATION. Daily encrypted backup 00:00 UTC, rolling 30 дней, RPO24h. Support Monday–Friday [07:00,15:00) UTC. RTO4 рабочих часа внутри этого окна. Hourly/RPO1h/local10–18 — исторические альтернативы v1.

Новые канонические файлы: 14_OPERATIONS.md, BUILD_RUN_CONFIG.md, schemas/deployment-config.schema.json, schemas/release-manifest.schema.json. Backend — Rust2024 modular monolith с ingress/worker/all/migrate/config-check режимами. Mini App — static React/TypeScript/Vite bundle; единственный backend API, same-origin static serving. Typed config загружается из одного JSON с явными CLI selectors и закрытыми secret references. Все будущие команды являются спецификацией интерфейса, без реализации или запуска.

Редактор проверяет clean checkout → build outputs → migration → synthetic startup → probes → upgrade/rollback. Authority: CHIEF_ENGINEER_UNDER_OWNER_DELEGATION. Реальные лица, домены и credentials — deployment inputs с fail-closed валидацией.

Final local files now provide selected BUILD-STACK-1 and normative OPS-DAILY-UTC-1. Dependency pins are selected compatibility coordinates, not a current-security assertion. Primary release references for subsequent implementation verification: https://blog.rust-lang.org/2025/02/20/Rust-1.85.0/ ; https://nodejs.org/en/blog/release/v22.14.0 ; https://www.postgresql.org/docs/release/16.8/ ; package coordinates are resolved by npm/package-lock and crates.io/Cargo.lock during separately authorised implementation. Primary release existence verified 2026-11-28 UTC: Rust1.85.0/Rust2024 and PostgreSQL16.8 via web primary pages; Node22.14.0 via HTTPS200 primary release page. This confirms release identity only, not current patch fitness.

Validation: JSON Schema2020-12 meta-validation passed for two new schemas. Release compatibility additionally requires schema_min<=migration_target<=schema_max, unique file paths, no traversal/symlink and actual file digest verification; these cross-field/file checks are normative CLI verifier rules. Config format requires URI/date-time format-aware validator and duplicate JSON key rejection before schema validation.

Config examples revised for manifest2, versioned secret references and auth startup registry inputs. Two schemas meta-valid; valid synthetic configuration passes; external effects, percent-encoded key, zero version and implicit-latest ref rejected.
```json
{
  "deployment_id": "synthetic-deployment-1",
  "region_id": "synthetic-region-1",
  "config_version": 1,
  "environment": "synthetic",
  "process_mode": "all",
  "database_ref": "file:///synthetic_db?version=1",
  "secrets_root": "/run/secrets/genezis",
  "public_origin": "http://127.0.0.1:8080",
  "assets_dir": "/opt/genezis/release/web",
  "migration_dir": "/opt/genezis/release/migrations",
  "external_effects_enabled": false,
  "allowed_browser_origins": [
    "http://127.0.0.1:8080"
  ],
  "webauthn_rp_id": "127.0.0.1",
  "trusted_issuer_registry_ref": "file:///synthetic_issuers?version=1",
  "trusted_reviewer_registry_ref": "file:///synthetic_reviewers?version=1",
  "custody_connection_descriptor_ref": "file:///synthetic_custody_connection?version=1",
  "op_public_origin": "https://op.synthetic.invalid",
  "op_bind": "127.0.0.1:8444",
  "op_session_hash_key_version": 1,
  "op_tls_certificate_ref": "file:///synthetic_op_tls_certificate?version=1",
  "op_tls_key_ref": "file:///synthetic_op_tls_key?version=1",
  "op_trust_bundle_ref": "file:///synthetic_op_trust_bundle?version=1",
  "op_trust_anchors_ref": "file:///synthetic_op_trust_anchors?version=1",
  "op_provider_client_ref": "file:///synthetic_op_provider_client?version=1",
  "op_broker_signing_key_ref": "file:///synthetic_op_broker_signing_key?version=1",
  "op_session_hash_key_ref": "file:///synthetic_op_session_hash_key?version=1",
  "recovery_profile_ref": "file:///synthetic_recovery_profile?version=1",
  "recovery_policy_ref": "file:///synthetic_recovery_policy?version=1",
  "entitlement_policy_ref": "file:///synthetic_entitlement_policy?version=1",
  "entitlement_policy_sha256": "0000000000000000000000000000000000000000000000000000000000000000"
}
```

A09 follow-up adds manifest2 transport, strict npm engines, locked vendor Telegram SDK, complete config controller/CAS/readback, strict versioned secret URI, typed auth roots, selected crypto adapters and diagnostic schema. No runtime execution. Three schemas are current outputs.

Final controller review: PENDING_RESTART persistable transition and restart CAS defined; --auth-fd request envelope specified; one-use installation permit resolves initial DB/config cycle without tenant grants. Two typed trusted registry schemas added. All five owned schemas meta-valid under Draft202012; targeted content assertions passed and credential-pattern scan zero hits.

CE operational continuation: OPERATIONAL_STORAGE.md and OPERATIONAL_INVENTORY.json define9 records/DDL/schema/keys/writers and transaction/recovery. Phase0 artifact checksum is noncircular, installation trust path and installer DB ref explicit. Six owned schemas meta-valid; positive NonceAllocation fixture valid and invalid nonce rejected. No runtime executed.

S3 retry alignment: RETRY-BOUNDED-1 accepted under chief delegation,8 total attempts, exponential1 cap300 full jitter with provider retry_after floor. Replaced config fixed array and max5. Static profile values checked by consts. UNKNOWN remains reconciliation-only; scheduled jitter/deadline/current auth rechecked. S3 must persist chosen next_eligible_at and count initial attempt in total8.

Current chief correction supersedes prior eight/full-jitter delta: RETRY-INDEXED-1 default5 total attempts, hard10, exact[1,5,30,120,600], saturating600 after fifth retry, provider floor and no UNKNOWN retry. Sources read: chief5b85af8 decision registry and S3 766a681 §10; S3 previous wording is a synchronization delta, not current authority. Schema default5/bounds1..10 and fixed array validated;5/10 pass11 fails.

Final operational crossreview: explicit install --installer-db-ref and postREADY --maintenance-db-ref with signed1h source descriptor outside runtime digest; permission activation/revoke and provenance checked. External CUSTODY-LEDGER-1 independent DB head/entry/checkpoint with strict schemas, CAS, durable writer, bounded retention and restore fence added. Machine inventory13 record types. CustodyHead positive fixture passes;version0 rejected. No payload secrets/runtime/publish.

Final machine inventory has9 application tables,3 separate custody tables and3 external descriptor/checkpoint types. Original command tables updated directly with full input flags. Independent custody nonce authority and runtime connection survive application restore/installer disable.

Critical dynamic-key closure: WrappedKeyMaterial independent custody store uses mounted static WRAP_ONLY KEK, external nonce reserve before AES-GCM wrap, SEALED material before product activation, no writable mount or DEK file. Product restore retires DEKs only; root KEK continues KEY_WRAP under independent nonce authority. Schema positive wrapped material passes; short ciphertext rejected. Inventory16 record types.

StageA ef8e164 selected: same application PG restricted ciphertext T0→getMe→T1 fresh reseal, candidate validity300s/scan60s/hard live purge360s per CE-R1-CUSTODY-01; tombstones37d, local custody_nonce_counter projection; independent key/nonce/wrappedDEK journal retained. SEC08 references chief RELEASE_TRUST/signed schemas and consumption binding fields synchronized into DDL/schema/inventory. No standalone release schema changes by ops.

Retention synchronized to chief 5ab1c8abdded9347c9df9afc81d1693b2ea48848; rejected24h candidate retention removed from current norms. Duplicate artifact verify authorization/trust flags removed. SEC08 still requires independent S1/S5 review, no PASS.

PrepareCase StageB3bced1b adopted with exact closed case projection/schema and source request/result. Durable external quota10/subject/rolling60s,2live/resource, immutableproof/intent/MAC identity,7states/CAS/signatures and terminal ambiguity behavior specified. All7 state fixtures schema-valid, not crypto/runtime. S3 T0version1 does not literally define T1version2 continuation: S4 typed PreparePhase/custody.prepare.verified.admit.v1 specified; caller/schema binding remains explicit PENDING_INTEGRATION. Chief retention300/60/360 overrides S3 stale24h.

OP-ENTRY-V1 adds separate OP-origin trust/provider/FIDO2 import and control-plane host,10 public children139 proposed total, full local/external OP inventory. Work personally under owner no-subagents directive; no new or resumed child processes. All runtime/live NOT_RUN.

Cold restore config refs are independent signed/pinned inputs; examples remain synthetic. No backup/recovery execution.

Current S3 d8cd637 config source joins: entitlement_policy_ref/digest included in exact approved configuration. Synthetic refs/digests only; no policy activation performed.

Current S3 d8cd637 config source joins: entitlement_policy_ref/digest included in exact approved configuration. Synthetic refs/digests only; no policy activation performed.
