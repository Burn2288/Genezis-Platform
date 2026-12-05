# DEV-22 — Privacy, Export & Recovery Barriers (`FUNCTIONAL_TEST`)

- **Base delivery (`DEV-21` accepted):** `51bcbf7346cef5b1ac05d04ac6de4117b8c48bac` (tree `57be0d609e32233fadcdbdd0b956fd579a7d38e1`)
- **DEV-21 independent audit reference:** `1d2ece733af62b1a80156d1429a38030417cf5b2` (`docs/auditor/DEV-21-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md`)
- **Working branch:** `dev/dev-22-privacy-export-restore`
- **CI control branch (`main`, unmodified):** `6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`

## Target Features & Level

- **Roadmap Task #17:** `FC-DATA-REGISTER`, `FC-DATA-EXPORT`, `FC-DATA-RESTORE`.
- **Level:** `FUNCTIONAL_TEST` (`FUNCTIONAL_TEST_FIRST_BUILD`, `audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`).
- **Deferred items preserved without `PASS`:**
  - `F14-01`, `F14-02`, `F17-02` = `DEFERRED_TO_LATER_FUNCTIONAL_TEST`
  - `F17-01` = `DEFERRED_TO_STANDARD`
- **Flags & Non-goals:** `production_ready=false`, `achieved_level=NONE`, `GUI_NOT_RUN=true`; no full Tasks #32–33 Profile/Handle, no live cold failover or RPO/RTO SLA measurements, no `Cargo.lock`/`vendor`/`docs/d2/v2`/`DEV-10`/`DEV-11` schema edits; next merge boundary `DEV-24`.

## 10-Stream Ownership (`ROOT + s1–s10`, 10% weight each, one file = one editor)

No subagents, nested swarms, or extra AI sessions are permitted for `s1`–`s10`.

| Stream | Weight | Physical File Ownership | Functional Scope |
|---|---|---|---|
| `ROOT` | — | `ENGINEER_PROMPT.txt`, `WORK.md`, `API_SEAMS.md`, `crates/runtime/src/authority/model.rs`, `crates/runtime/src/project_team/authority_bridge.rs`, `crates/runtime/src/lib.rs`, `HANDOFF.md` | Seam contracts, additive `Action::DataExport`/`SubmissionPrivacy`, branch integration, CI launch, final handoff |
| `s1` | 10% | `crates/runtime/src/privacy/register.rs` | `FC-DATA-REGISTER` policy table & active runtime enforcement (owner, purpose, visibility, recipients, retention 7d/14d/30d/>=37d/90d, correction/deletion/export rules) |
| `s2` | 10% | `crates/runtime/src/privacy/model.rs`, `crates/runtime/src/privacy/store.rs` | Canonical `PrivacyState`, `PrivacyScopeInput`/`PrivacyScope`, CR-13 jobs/watermarks/ACKs/tombstones, external `ExternalControlStore`/`SnapshotStore`/`ExportArtifactStore` |
| `s3` | 10% | `crates/runtime/src/privacy/authority.rs` | Server-derived `TENANT`/`GLOBAL_OWNER` resolution, explicit `data.export`/`submission.self_or_privacy_agent` authority, OP/Deployment JIT non-export isolation, `enforce_read_gate` |
| `s4` | 10% | `crates/runtime/src/privacy/correction.rs` | `CR-13.submission.correct.v1`, `CR-13.submission.delete.v1`, `CR-13.correction.read.v1`, `delete_global_profile`, `purge_tenant_subject`, immediate denial & cleanup status |
| `s5` | 10% | `crates/runtime/src/privacy/export_build.rs` | `CR-13.export.request.v1` -> `QUEUED` -> real PKZIP `.zip` redacted artifact (`READY`, 24h TTL, SHA-256), excluding foreign/credentials/cookies/tokens/secrets/out-of-range |
| `s6` | 10% | `crates/runtime/src/privacy/export_delivery.rs` | `CR-13.export.read.v1` (zero side-effect receipt), `CR-13.export.download.issue.v1` (explicit receipt bound to Session/job/epochs, max 5 live), closed `redeem_download` & safe audit |
| `s7` | 10% | `crates/runtime/src/privacy/quorum.rs` | Sealed manifests, real `SOURCE`/`PROJECTION`/`JOBS`/`CACHE`/`RESTORE` consumers, exact member/generation/digest ACK matching, 5-lane quorum for `TENANT` & `GLOBAL_OWNER` |
| `s8` | 10% | `crates/runtime/src/privacy/{restore.rs,mod.rs,service.rs,isolated.rs,demo.rs}`, `crates/runtime/src/command_dispatch/{privacy.rs,mod.rs,policy.rs,registry.rs,execution.rs,dispatcher.rs}`, `crates/runtime/src/mfa/{mod.rs,store.rs}`, forwarding 2-liners in `crates/runtime/src/{project_team,byob,event_inbox,effect_outbox,rules,rule_automation,support_tickets,op_case}/demo.rs`, `crates/runtime/examples/dev22_privacy.rs`, `docs/development/DEV-22/stream-8/INTERFACE.md` | Restore barriers (`RESTORE_LOCKED`, stale/missing control & generation denial, post-quorum resume), Registry/Dispatcher/`MfaState.privacy` + snapshot PG support, `privacy::demo::DemoApp`, CLI demo |
| `s9` | 10% | `docs/development/DEV-22/run_functional.py`, `crates/runtime/tests/dev22_functional.rs` | GitHub Actions isolated Linux CI runner + single connected 10-criterion functional integration test + DEV-20/DEV-21 regressions |
| `s10` | 10% | `docs/development/DEV-22/stream-10/PREFLIGHT_REVIEW.md`, `docs/development/DEV-22/stream-10/RUN_SUMMARY.md`, `docs/development/DEV-22/stream-10/results/**` | Pre-CI static review + safe bounded CI artifact capture (`CI_RUN_MANIFEST.json`, `RESULT_SUMMARY.json`, `functional.stdout.txt`, zero private data) |

## Ten Mandatory `FUNCTIONAL_TEST` Criteria

1. Workspace and isolated functional target/example compile cleanly with Cargo/Rust `1.85.0 --locked`.
2. Data Register (`answer/submission`, `profile`, `credential`, `security` + retention fixtures) enforces owner, purpose, visibility, retention, and usage policies.
3. Server distinguishes `TENANT{tenant_id}` and `GLOBAL_OWNER{owner_subject_id}`; foreign scope rejected; tenant purge preserves global profile; global deletion preserves operational identity/membership.
4. Authorized correction (`CR-13.submission.correct.v1`) mutates durable state, creates watermark/status (`CR-13.correction.read.v1`), and prevents stale representation reads.
5. Authorized export request (`CR-13.export.request.v1`) builds `ExportJob` and one actual redacted artifact; foreign scope and unauthorized role denied.
6. Export status (`CR-13.export.read.v1`) never mints receipt; explicit `CR-13.export.download.issue.v1` mints session/job-bound receipt; redeem returns actual artifact; expiry/revocation/redaction/audit verified.
7. Deletion (`CR-13.submission.delete.v1` + global profile deletion) closes visibility immediately; `SOURCE`/`PROJECTION`/`JOBS`/`CACHE` consumers execute real work; incomplete cleanup stays `PENDING`/`APPLYING` without exposing deleted data.
8. Exact 5-lane sealed quorum (`SOURCE`, `PROJECTION`, `JOBS`, `CACHE`, `RESTORE`) verified separately for `TENANT` and `GLOBAL_OWNER`; missing lane, wrong scope, or wrong generation blocks completion.
9. Restore barrier starts in `RESTORE_LOCKED`, applies unrolled `ExternalControlStore` privacy/revocation state, denies stale/corrupt `RESTORE` generation, and resumes strictly after valid 5-lane quorum without resurrecting deleted data or revoked authority.
10. CLI demo client (`dev22_privacy`) and functional test demonstrate the integrated DEV-22 flow and directly impacted DEV-20 support tickets and DEV-21 `OP_CASE` diagnostics regressions.
