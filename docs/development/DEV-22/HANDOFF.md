# DEV-22 Engineering Handoff — Privacy, Export & Recovery Barriers (`FUNCTIONAL_TEST`)

- **Status:** `READY_FOR_DEV_22_AUDIT`
- **Engineering progress:** `100`
- **Swarm:** `GENEZIS-Platform ROOT + S1-S10` (ROOT + strictly 10 independent streams `s1`–`s10`, all `waiting`/`IDLE`, zero subagents or nested swarms)
- **Audit / Readiness flags:**
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST` (independent Chief Auditor №8 review remains separate; engineering completion does not grant independent `PASS`)
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - `GUI_NOT_RUN`: `true`
  - **Next planned merge milestone:** `DEV-24` (`main` untouched)
  - **Next task gating:** `DEV-23` is NOT started automatically and awaits Chief Auditor №8 acceptance + owner authorization.

---

## 1. Provenance & Exact Commit Distinction

- **Repository:** `https://github.com/Burn2288/Genezis-Platform`
- **Working branch:** `dev/dev-22-privacy-export-restore`
- **Exact Base Delivery (`DEV-21` accepted):** `51bcbf7346cef5b1ac05d04ac6de4117b8c48bac` (tree `57be0d609e32233fadcdbdd0b956fd579a7d38e1`)
- **DEV-21 Independent Audit Report:** `1d2ece733af62b1a80156d1429a38030417cf5b2` (`docs/auditor/DEV-21-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md`)
- **CI control branch (`main`, unmodified):** `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e` (tree `d301492afc437a58569fed40268efa3f147c8652`)
- **Exact Tested Source Commit (`S22`):** `2092fe5e115897a6901372952ae21ecb7b5f66b9`
- **Exact Tested Source Tree (`S22_TREE`):** `1db8940b9984f354ac0168ba1e5d5effec3a5cd9`
- **Post-Source Docs-Only Descendants:**
  - `8403531ce019302524572c6cc3e5525c940d1d9c` (`dev/dev-22-s10` fast-forward): safe bounded CI evidence + `RUN_SUMMARY.md` under `docs/development/DEV-22/stream-10/`
  - Current delivery HEAD (`docs/development/DEV-22/HANDOFF.md` added; no self-SHA embedded; `git diff --name-only 2092fe5e115897a6901372952ae21ecb7b5f66b9..HEAD` touches strictly `docs/development/DEV-22/stream-10/**` and `docs/development/DEV-22/HANDOFF.md`).

---

## 2. Scope Delivered (Task #17: `FC-DATA-REGISTER`, `FC-DATA-EXPORT`, `FC-DATA-RESTORE`)

### File Ownership & Delivered Modules (`S1`–`S10` + `ROOT`)
- **ROOT:**
  - `docs/development/DEV-22/{ENGINEER_PROMPT.txt,WORK.md,API_SEAMS.md,HANDOFF.md}`
  - `crates/runtime/src/authority/model.rs` (additive `Action::DataExport`, `Action::SubmissionPrivacy`, `Action::ALL` = 20, `Role::default_actions() == &[]` preserved)
  - `crates/runtime/src/project_team/authority_bridge.rs` (explicit owner root grant updated with `Action::DataExport` and `Action::SubmissionPrivacy`)
  - `crates/runtime/src/lib.rs` (`#[cfg(target_os = "linux")] pub mod privacy;`)
- **`s1`:** `crates/runtime/src/privacy/register.rs` — `DataRegister` over 11 `DataCategory` variants (`AnswerSubmission`, `Profile`, `Credential`, `SecurityAudit`, `Draft`, `Attribution`, `Diagnostics`, `TicketRestriction`, `Backup`, `ClosedOperation`, `PrivacyLedger`), active `check_usage` enforcement, retention windows (`7d`/`14d`/`30d`/`>=37d`+`max_restore_horizon_ts`/`90d`), `summary_json`.
- **`s2`:** `crates/runtime/src/privacy/{model.rs,store.rs}` — canonical `PrivacyState`, `PrivacyScopeInput` (`GLOBAL_OWNER{}` carries zero client UID), `PrivacyScope`, CR-13 job/watermark/ACK/tombstone/export/receipt structs, `ExternalPrivacyControlState`, atomic non-symlink `0700`/`0600` `ExternalControlStore`/`ExportArtifactStore`/`SnapshotStore`.
- **`s3`:** `crates/runtime/src/privacy/authority.rs` — server-derived `TENANT`/`GLOBAL_OWNER` scope resolution, explicit grant chain checks without role shortcuts, OP/Deployment JIT non-export isolation, `enforce_read_gate` against `RestoreLocked`/stale generation/revocations/watermarks.
- **`s4`:** `crates/runtime/src/privacy/correction.rs` — `CR-13.submission.correct.v1`, `CR-13.submission.delete.v1`, `CR-13.correction.read.v1`, `delete_global_profile`, `purge_tenant_subject` with immediate visibility denial and strict `TENANT` vs `GLOBAL_OWNER` separation.
- **`s5`:** `crates/runtime/src/privacy/export_build.rs` — `CR-13.export.request.v1` + `materialize_export_job` with pure-Rust method-0 PKZIP builder, Data Register/scope/range/watermark filtering, defense-in-depth redaction scan, `24h` TTL.
- **`s6`:** `crates/runtime/src/privacy/export_delivery.rs` — side-effect-free `CR-13.export.read.v1`, explicit `CR-13.export.download.issue.v1` (bound to Session/epochs/job, max 5 live receipts, `ExportJob.version` unchanged), single-use `redeem_download` with SHA-256 verification and `private, no-store` transport metadata, safe `ExportAuditRecord`.
- **`s7`:** `crates/runtime/src/privacy/quorum.rs` — sealed 5-lane manifests, real `SOURCE`/`PROJECTION`/`JOBS`/`CACHE`/`RESTORE` consumers, exact member/scope/target/revision/digest/generation ACK validation, deduplicated distinct-lane 5-lane quorum separately for `TENANT` and `GLOBAL_OWNER`.
- **`s8`:**
  - `crates/runtime/src/privacy/{restore.rs,mod.rs,service.rs,isolated.rs,demo.rs}`
  - `crates/runtime/src/command_dispatch/{privacy.rs,mod.rs,policy.rs,registry.rs,execution.rs,dispatcher.rs}`
  - `crates/runtime/src/mfa/mod.rs` (`MfaState.privacy`) + forwarding hooks in `{project_team,byob,event_inbox,effect_outbox,rules,rule_automation,support_tickets,op_case}/demo.rs`
  - `crates/runtime/examples/dev22_privacy.rs` & `docs/development/DEV-22/stream-8/INTERFACE.md`
- **`s9`:** `docs/development/DEV-22/run_functional.py` & `crates/runtime/tests/dev22_functional.rs`
- **`s10`:** `docs/development/DEV-22/stream-10/{PREFLIGHT_REVIEW.md,RUN_SUMMARY.md}` & `docs/development/DEV-22/stream-10/results/functional-01/{CI_RUN_MANIFEST.json,RESULT_SUMMARY.json,functional.stdout.txt}`

---

## 3. Isolated Linux GitHub Actions CI Verification

- **Workflow:** `.github/workflows/functional-test-ci.yml` (`--ref main` `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`, `mode=functional`, `expected_criteria=1,2,3,4,5,6,7,8,9,10`)
- **Run:** [`47571958298`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47571958298) (`job 145836599761`, `run_label: dev22-functional-01`)
- **Verified CI Artifact (1 of 1):** `genezis-ci-functional-dev22-functional-01-47571958298-1` (id `15954900489`)
- **Manifest (`CI_RUN_MANIFEST.json`):** `status: RUNNER_PASSED`, `preflight_ok: true`, `runner_exit: 0`, `cleanup_ok: true`, `verified_commit == 2092fe5e115897a6901372952ae21ecb7b5f66b9`, `verified_tree == 1db8940b9984f354ac0168ba1e5d5effec3a5cd9`, `cargo 1.85.0` / `rustc 1.85.0` `--locked`
- **Summary (`RESULT_SUMMARY.json`):** `status: FUNCTIONAL_SCENARIOS_PASSED`, `build_exit: 0`, `test_exit: 0`, `cleanup_ok: true`, `GUI_NOT_RUN: true`, `production_ready: false`, `achieved_level: NONE`

| Criterion | Status | Verified Coverage (`crates/runtime/tests/dev22_functional.rs`) |
|---|---|---|
| 1 | `PASS` | Clean isolated Linux Rust `1.85.0` `--locked` default-check, `dev22_privacy` example build, `dev22_functional` test build, & TLS PostgreSQL startup |
| 2 | `PASS` | `DEV22_CRITERION_02=PASS`: 11-category `DataRegister` summary, retention windows (`7d`/`14d`/`30d`/`>=37d`+`max_restore_horizon_ts`/`90d`), `CREDENTIAL`/`SECURITY_AUDIT` export/delete denials |
| 3 | `PASS` | `DEV22_CRITERION_03=PASS`: Server-derived `GLOBAL_OWNER{}` vs `TENANT`, extra client `owner_subject_id` rejection, `purge_tenant_subject` preserving global profile, `delete_global_profile` preserving operational membership |
| 4 | `PASS` | `DEV22_CRITERION_04=PASS`: `CR-13.submission.correct.v1` (`CORRECTED`), stale version/read denial, 5-lane watermark confirmation -> updated view without internal notes |
| 5 | `PASS` | `DEV22_CRITERION_05=PASS`: `CR-13.export.request.v1` (`QUEUED`) & redacted ZIP materialization (`READY`), role/outsider/foreign/`privacy_op_export_attempt` (`handler_calls == 0`) denials |
| 6 | `PASS` | `DEV22_CRITERION_06=PASS`: `CR-13.export.read.v1` side-effect-free, explicit `CR-13.export.download.issue.v1` (`ExportJob.version` unchanged), `privacy_download` ZIP/redaction check, single-use/expiry/revoke denials, safe audit |
| 7 | `PASS` | `DEV22_CRITERION_07=PASS`: `CR-13.submission.delete.v1` immediate visibility & export closure, `read_correction` incomplete pre-quorum, 4-lane (`SOURCE`/`PROJECTION`/`JOBS`/`CACHE`) execution leaves `confirmed: false` |
| 8 | `PASS` | `DEV22_CRITERION_08=PASS`: Negative duplicate/wrong-scope/wrong-digest/wrong-generation ACK rejections + separate full 5-lane `TENANT` and `GLOBAL_OWNER` quorums |
| 9 | `PASS` | `DEV22_CRITERION_09=PASS`: Old PG snapshot restore + unrolled `ExternalControlStore`, missing-control fail-closed check, `RESTORE_LOCKED` barrier, stale generation denial, post-quorum reopen without resurrecting deleted data or revoked authority |
| 10 | `PASS` | `DEV22_CRITERION_10=PASS`: Integrated `DemoApp` route, DEV-20 `support_call` pagination (`limit: 1` / `5`, zero `STAFF_ONLY` leakage), DEV-21 `op_case`/`op_read` regressions, and stdout secret scan |

---

## 4. CLI Demo Usage (`crates/runtime/examples/dev22_privacy.rs`)

Profile-gated to `#[cfg(all(feature = "dev07-isolated-harness", debug_assertions, target_os = "linux"))]`, synthetic fixture `SYNTHETIC_NO_REAL_DATA`, NDJSON lines over stdin/stdout (64 KiB max line):
- Isolated build: `cargo +1.85.0 build -p genezis-runtime --example dev22_privacy --features dev07-isolated-harness --locked`
- Supported routes: `project`, `support`, `rules`, `automation`, `privacy`, `privacy_download`, `op_seed_trust`, `op_auth`, `op_case`, `op_read`, `attempt_tenant_on_op`, `privacy_op_export_attempt`.

---

## 5. Simulations, Boundaries & Deferred Items

- **Simulations / Harness bounds:** Executed in GitHub-hosted Linux Docker containers with ephemeral TLS PostgreSQL (`docs/development/DEV-10/migrations/001_isolated_identity_session.sql`, `docs/development/DEV-11/migrations/001_isolated_mfa.sql`) and `DemoApp` synthetic records (`SYNTHETIC_NO_REAL_DATA`); external control journal, PG snapshots, and private ZIP exports stored in `/private/dev22` (`DEV22_PRIVATE_STORAGE_DIR`). Full Tasks #32–33 Profile/Handle, live cold-recovery failover, RPO/RTO SLA metrics, and GUI checks (`GUI_NOT_RUN: true`) are out of `FUNCTIONAL_TEST` scope.
- **Immutable paths preserved:** `docs/d2/v2`, `Cargo.lock`, `vendor/*`, `main`, `DEV-10`/`DEV-11` SQL schemas, and DEV-01–21 results untouched.
- **Deferred items (preserved without `PASS`):**
  - `F14-01`: `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F14-02`: `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-02`: `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-01`: `DEFERRED_TO_STANDARD`
