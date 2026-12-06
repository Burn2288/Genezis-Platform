# DEV-23-CORRECTION-R1 ENGINEERING HANDOFF — CORE RUNTIME & OPERATIONAL COMMANDS

**Status:** `READY_FOR_DEV_23_REAUDIT`  
**Blockers Resolved:** `B23-01=RESOLVED`, `B23-02=RESOLVED`, `B23-03=RESOLVED`, `B23-04=RESOLVED`  
**Audit 2:** `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`  
**Governance Flags:** `correction_progress=100`, `criteria=10/10 PASS`, `production_ready=false`, `achieved_level=NONE`, `GUI_NOT_RUN=true`

---

## 1. Authoritative Git & CI References

| Artifact / Ref | Commit SHA | Tree SHA | Notes |
|---|---|---|---|
| **Prior DEV-23 Delivery (`dev23-functional-04`)** | `1dc180cd8b55de03a9be84dd0532accdc573089c` | `588a9e4d588db640bcf1c2aff658d85a7da81c4f` | Prior Tested Source `d16b3fee162fceb3731964632d580b24750c9682`, CI `47586217994` (`10/10 PASS`) — preserved |
| **Base Delivery (`DEV-22-CORRECTION-R1`)** | `97e1954dd9d0874bed5e88a66bd7d52f65621033` | `fa9e50896f542aba233f31a1992d6cbf8119d3aa` | Preserved upstream delivery |
| **Protected `main` (CI Control Ref)** | `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` | `d301492afc437a58569fed40268efa3f147c8652` | Unchanged (`git rev-parse origin/main == 6a2ad0d6...`) |
| **R1 Tested Source (`S23-R1-v2`)** | `85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300` | `d5053193dc0b63bffd1cd2cce2bada304285619e` | Verified end-to-end on GitHub Actions CI run `47623109556` |
| **Working Branch** | `dev/dev-23-core-runtime-operations` | — | Post-Tested-Source commits contain strictly archived CI evidence & docs only (no self-SHA embedded) |

- **Passing R1 GitHub Actions Run:** `https://github.com/Burn2288/Genezis-Platform/actions/runs/47623109556` (`run_label=dev23-functional-06`, `mode=functional`)
- **Passing R1 Artifact:** `genezis-ci-functional-dev23-functional-06-47623109556-1`
- **Archived Safe Evidence (`functional-06`, LF-only verbatim copies):**
  - `docs/development/DEV-23/stream-10/results/functional-06/CI_RUN_MANIFEST.json` (`1369` bytes, sha256 `0e3537c5075c8896e0dd1dff22ed2fa175fdb9b0a8e640fcaa384cbc6811e5cb`)
  - `docs/development/DEV-23/stream-10/results/functional-06/RESULT_SUMMARY.json` (`535` bytes, sha256 `17f57189b7268e642ceac92987d77931b235f2f1a6106eae83f119374385c6c5`)
  - `docs/development/DEV-23/stream-10/results/functional-06/functional.stdout.txt` (`382` bytes, sha256 `40bf5c812c6f2f740b466255cee3c1676e0ca4ec7a7d161c97807081d4fe0d6a`)
  - `docs/development/DEV-23/stream-10/RUN_SUMMARY_R1.md`
- **Preserved Prior DEV-23 Historical Runs (`dev23-functional-01..05`):**
  - `dev23-functional-01..04` (ending in initial PASS `47586217994`) preserved intact in `docs/development/DEV-23/HANDOFF.md`, `docs/development/DEV-23/stream-10/RUN_SUMMARY.md`, and `docs/development/DEV-23/stream-10/results/functional-04/*`.
  - `dev23-functional-05` (`https://github.com/Burn2288/Genezis-Platform/actions/runs/47621610918` on `cfd4191bbedf39fc7487e1e1250bfa44262b282e`): passed `unit-core`, `unit-core-ops`, `regression-dev20-22`, `build-core`, and `build-functional`; failed in `functional` at `PANIC_dev23_functional.rs_353` (`wait_for_live` 15s timeout because unoptimized debug `genezis-core` triple SHA-256 verification during `verify_release_bundle` exceeded 15s under R1 startup checks). Fixed in `85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300` by building `genezis-core` with `--release --locked` in `docs/development/DEV-23/run_functional.py`, adding `PANIC_C<last_c>` telemetry in `classify_safe_failure`, and raising `wait_for_live` deadline from `15s` to `30s` (with `try_wait()` early-exit detection intact).
- **CI Outcome (`dev23-functional-06`, run `47623109556`):**
  - `CI_RUN_MANIFEST.json`: `status = RUNNER_PASSED`, `runner_exit = 0`, `preflight_ok = true`, `cleanup_ok = true`, `verified_commit = 85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300`, `verified_tree = d5053193dc0b63bffd1cd2cce2bada304285619e`, `audit_2 = NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready = false`, `achieved_level = NONE`.
  - `RESULT_SUMMARY.json`: `status = FUNCTIONAL_SCENARIOS_PASSED`, `build_exit = 0`, `test_exit = 0`, `criteria = 1..10 PASS`, `cleanup_ok = true`, `production_ready = false`, `achieved_level = NONE`, `GUI_NOT_RUN = true`.
  - `functional.stdout.txt`: `DEV23_CRITERION_01=PASS` through `DEV23_CRITERION_10=PASS` in `29.18s` (`test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`).

---

## 2. Remediation Matrix (`B23-01` .. `B23-04` -> `RESOLVED`)

| Blocker | Resolution & Authoritative Symbols / Files | Verified Test Coverage (`47623109556`) |
|---|---|---|
| **`B23-01`** | Connected `config_native.rs` (`verify_and_consume_op_operation`, `--op-authority-store` wired in `apps/core/src/main.rs`, `core_ops/mod.rs`, `authority_port.rs`) to real DEV-21 `OpAuthorityStore` (`OpCaseState` extensions in `op_case/{model.rs,jit.rs,session.rs}`: `ConfigApply`, `ConfigActivate`, `ReleaseSwitch`, `OpConfigApply`, `OpConfigActivate`, `OpConfigMigrate`, `OpReleaseSwitch`, `authenticate_deployment_session`). Verifies active `OP_SESSION`, `Open` deployment `OpCase`, active `JitGrant`, independent `OpApproval` (`assert_distinct_independent_principals`), persisted `OpMutationReceipt` (`request_receipt_id` vs `decision_receipt_id`), and single-use `OpProof` (`<=120s`, exact action/target/version/digest binding); fails closed (`69`) when authority store is missing. | `unit-core`, `unit-core-ops`, `regression-dev20-22` (`op_case::`), and `dev23_functional` Criterion 07 (negative wrong-kind/revoked JIT/reused receipt/reused proof + positive `read`/`status`/`propose`/`apply` `PENDING_RESTART`/restart-preserved/`activate` with fresh `OpProof`). |
| **`B23-02`** | Removed raw `RecoverySnapshot`/`RecoveryProjection` JSON fallback (`RecoveryFileView` deleted in `http_server.rs` and `mod.rs`). Enforced single authoritative verifier `restore_budget::verify_authoritative_recovery_state` checking safe non-symlink paths for `--recovery-state` and `--recovery-trust` (`ColdRecoveryTrustRegistry`), all 19 `RecoveryControlStore` keys, strict `ExternalControlStore` consistency, mandatory-target SHA-256 & 5-lane quorum, and strict Ed25519 `RecoveryReadyAck`. Preserved Genesis readiness without ACK; wired `DbProbeWorker` + `LiveDbProbe` (`cold_restore_ever_started`) on live `serve` so Genesis file spoofing over post-cold DB fails closed (`503 NOT_READY`). | `unit-core-ops`, `dev23_functional` Criteria 04/05 (`serve-forged-dto` raw `RecoverySnapshot` JSON rejected across all 5 surfaces `503`), and Criterion 09 (`RESTORE_LOCKED` `503`, `--reset-to-genesis` denied `78`, missing/stale ACK stays closed, full valid `reopen` opens post-cold readiness). |
| **`B23-03`** | Removed `auth_fd_verified: bool` self-attestation in `migrate.rs` and hardcoded `ColdRestoreController` in `mod.rs` (`cli_recovery`). `migrate apply` now requires `--op-authority-store` and verifies real DEV-21 `ConfigMigrate` OP authority against DB UTC time after acquiring advisory lock. `release switch` (`release_controller.rs`) verifies real DEV-21 `ReleaseSwitch` OP authority using authoritative OS `SystemTime::now()` (ignoring forged caller `now_utc`), re-validating live authority between `prepare` and `execute` before consuming proof. `cli_recovery restore|reopen|status` enforces `--recovery-trust` and signed Ed25519 `--recovery-auth-fd` (`SignedRecoveryOperationAuth` in domain `GENEZIS_COLD_RECOVERY_AUTH_V1`), rejecting OP/Tenant/Installation tokens (`78`). | `unit-core-ops` + `dev23_functional` Criteria 03 (`migrate`), 08 (`release switch`), and 09 (`recovery restore|reopen|status`). |
| **`B23-04`** | Enforced unified `DOC-P04` `evaluate_readiness` across all 5 admission surfaces in `readiness.rs`, `http_server.rs`, `config_native.rs`, and `mod.rs`: (1) `ProductStartup` in `cli_serve`; (2) `ProductIngress` on `GET /health/ready` and `POST /v2/contracts/{childID}`; (3) `WorkerAdmission` on periodic worker ticks AND `POST /internal/worker/admit` via `WorkerIntakeState::admit_bounded_work` executing bounded no-effect `event_inbox::model` / `effect_outbox::model` work (`external_effects_enabled=false`, `UNKNOWN` preserved); (4) `OpEntry` on `0600` Unix `--config-socket` (`OpEntryGate`) AND `POST /v2/op/entry` verifying active `OpAuthorityStore` session; (5) `BootstrapAdmission` on `POST /v2/bootstrap/admit`. | `unit-core-ops` + `dev23_functional` Criteria 04/05 (live checks across `--mode all|ingress|worker` + `serve-forged-dto` denying all 5 surfaces) + Criteria 07 and 09 (Unix socket & `/v2/op/entry` & `/v2/bootstrap/admit` denied when `RESTORE_LOCKED`, reopened post-cold). |

---

## 3. Protected Paths, Swarm Roster & Preserved Governance Boundaries

- **Post-Tested-Source diff (`85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300..HEAD`):** Strictly documentation and archived safe CI results under `docs/development/DEV-23/` (`results/functional-06/*`, `RUN_SUMMARY_R1.md`, `CORRECTION_R1_HANDOFF.md`); zero edits to executable code, tests, Cargo manifests, lockfiles, or runner scripts after `85d71fa2b0e094cc5e417fe6bdfaf5b1d8c14300`.
- **Protected paths untouched since `1dc180cd8b55de03a9be84dd0532accdc573089c` (`HANDOFF.md`, `results/functional-04/*`, `RUN_SUMMARY.md`, `Cargo.lock`, `Cargo.toml`, `vendor/`, `docs/d2/v2/`, `docs/development/DEV-10/migrations/*.sql`, `docs/development/DEV-11/migrations/*.sql`, and `origin/main` `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`).**
- **Preserved closed blockers:** `B22-01 = RESOLVED`, `B22-02 = RESOLVED`.
- **Preserved deferred requirements (NOT marked PASS, NOT implemented in DEV-23):**
  - `F14-01 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F14-02 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-02 = DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-01 = DEFERRED_TO_STANDARD`
- **Swarm discipline:** Executed strictly using the existing `GENEZIS-Platform ROOT + S1-S10` swarm with exclusive physical file ownership; zero extra streams or child AI agents created (`s1` remained unused/IDLE throughout R1).

---

**Ready for `DEV-23` independent re-audit by Главный аудитор №8 (`READY_FOR_DEV_23_REAUDIT`). DEV-24, Mini App, and `main` merge remain stopped pending explicit acceptance and authorization.**
