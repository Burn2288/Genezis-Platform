# DEV-22-CORRECTION-R1 Engineering Handoff

- **Status:** `READY_FOR_DEV_22_REAUDIT`
- **correction_progress:** `100`
- **B22-01:** `RESOLVED` (Global Profile Deletion Lifecycle)
- **B22-02:** `RESOLVED` (Restore Barrier Completeness)
- **criteria:** `10/10 PASS`
- **Audit / Readiness flags:**
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST` (independent Chief Auditor №8 review remains separate)
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - `GUI_NOT_RUN`: `true`
  - `main` (`6a2ad0d6d9f4b0bf9d10143721c575bafb03b92e`): unmodified
  - **Next planned merge milestone:** `DEV-24` (`DEV-23` not started)

---

## 1. Provenance & History Preservation

- **Branch:** `dev/dev-22-privacy-export-restore`
- **Base DEV-22 Delivery:** `e6b3a1c30b37d6a5b621e143ac4cc71378f32710`
- **Audit report (`PARTIAL_WITH_EXPLICIT_BLOCKERS`):** `7661cf577ac6dd92bd66e1ebbf3d53874b28ffbb` (`docs/auditor/DEV-22-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md`)
- **Preserved Initial CI (`functional-01`):** Run [`47571958298`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47571958298) on original Tested Source `2092fe5e115897a6901372952ae21ecb7b5f66b9` (`docs/development/DEV-22/stream-10/results/functional-01/**` & `RUN_SUMMARY.md` intact)
- **New Tested Source (`S22_R1`):** `2d66ef44794de05791602b5688d5cf05a70d9a7c`
- **New Tested Source Tree (`S22_R1_TREE`):** `8654fddb270d16cdeb2b2da2e53857c31c91df3d`
- **Post-Source Docs-Only Descendants (`2d66ef44..HEAD`):**
  - `e7b2ceae1c59377ef6579dc9bf04bab9eb23efde` (`dev/dev-22-r1-s10` fast-forward): `docs/development/DEV-22/stream-10/{RUN_SUMMARY_R1.md,results/functional-02/{CI_RUN_MANIFEST.json,RESULT_SUMMARY.json,functional.stdout.txt}}`
  - Current delivery commit adding `docs/development/DEV-22/CORRECTION_R1_HANDOFF.md` (no self-SHA embedded).

---

## 2. Targeted Code Fixes (`e6b3a1c3..2d66ef44`)

### `B22-01` — Global Profile Deletion Lifecycle (`RESOLVED`)
1. `crates/runtime/src/privacy/correction.rs` (`delete_global_profile`, lines 816–985; lines 846, 881, 926):
   - Wipes `display_name`, `bio`, `context_ids` immediately while persisting `GlobalProfileState::DeletionPending` and returning `"state": "DELETION_PENDING"`, keeping `CorrectionJobStatus::Applying` and sealed 5-lane `WatermarkState::Pending` until quorum confirms. Operational `Identity` and `Membership` remain untouched.
2. `crates/runtime/src/privacy/quorum.rs` (`execute_source_lane` lines 484–502; `finalize_confirmed_target_state` lines 928–970):
   - `SOURCE` and the other cleanup lanes no longer promote targets to terminal `Deleted` prematurely (`DeletionPending` persists through 4 lanes).
   - `finalize_confirmed_target_state` transitions `GlobalProfileState::Deleted` (and `SubmissionState::Deleted`) atomically with `CorrectionJobStatus::Confirmed` and `WatermarkState::Confirmed` strictly inside `if summary.confirmed`.
3. `crates/runtime/src/privacy/restore.rs` (`restore_from_snapshot` replay lines 321–399):
   - Unfinished external deletions (`WatermarkState::Pending`) stay `DeletionPending` (`Applying`) during snapshot replay; terminal `Deleted` is set only when the replayed watermark was already `Confirmed` or after new-generation 5-lane quorum confirmation.
4. `crates/runtime/src/privacy/service.rs` (`PrivacyCommand::ReadGlobalProfileDeletionStatus`, lines 132, 612) & `docs/development/DEV-22/stream-8/INTERFACE.md`:
   - Exposes owner-scoped operation/profile deletion status (`state`, `correction_status`, `remaining_consumers`) without ever returning deleted personal fields (`display_name`, `bio`, `context_ids`); ordinary profile reads remain denied.
5. `crates/runtime/tests/dev22_functional.rs` (Criteria 03, 08, 09):
   - Verifies `"DELETION_PENDING"` immediately after request and after 4 cleanup consumers, denial of content reads at every stage, `"DELETED"` + `"CONFIRMED"` strictly after exact 5th `RESTORE` ACK, and preserved operational project memberships.

### `B22-02` — Restore Barrier Completeness (`RESOLVED`)
1. `crates/runtime/src/privacy/model.rs` (`RestoreTargetRequirement` line 481; `RestoreBarrierState::required_restore_targets` line 500):
   - Stores server-authoritative generation-bound target requirements directly inside `RestoreBarrierState`.
2. `crates/runtime/src/privacy/restore.rs` (`restore_from_snapshot` line 207; `attempt_restore_reopen` line 549):
   - `restore_from_snapshot` collects every diverged or incomplete target across snapshots/external control, discards stale terminal ACKs and copied `READY` flags, seals a fresh generation-bound watermark per mandatory target into `required_restore_targets`, and preserves tombstones, revocations, privacy watermarks, and `unknown_effect_ids`.
   - `attempt_restore_reopen` accepts only `Option<&str>`, rejects empty `required_restore_targets`, rejects arbitrary substitute or stale-generation watermarks, and verifies valid 5-lane quorum + exact current-generation `RESTORE` ACK for **every** mandatory target before promoting `RestoreBarrierStatus::Normal`.
3. `crates/runtime/tests/dev22_functional.rs` (Criterion 09):
   - Captures snapshot over two live targets (`sub_del_after_snap` `TENANT` + `prof_del_after_snap` `GLOBAL_OWNER`), completes Target 1 pre-snapshot-restore and leaves Target 2 `DELETION_PENDING` post-snapshot, verifies `required_restore_targets.len() == 2` and unfinished replay stays `DELETION_PENDING`, rejects stale gen-1 watermark, rejects arbitrary unrelated 5-lane watermark, rejects partial completion (5-lane Target 1 + 4-lane Target 2 missing `RESTORE` ACK keeps `RESTORE_LOCKED`), and permits reopening strictly after Target 2 receives its 5th `RESTORE` ACK without resurrecting deleted data or revoked sessions.

---

## 3. Confirming GitHub Actions CI (`dev22-functional-02`)

- **Run:** [`47574930287`](https://github.com/Burn2288/Genezis-Platform/actions/runs/47574930287) (`job 145845972528`, `--ref main`, `mode=functional`, `run_label=dev22-functional-02`)
- **Verified Artifact (1 of 1):** `genezis-ci-functional-dev22-functional-02-47574930287-1` (id `15956260890`)
- **Manifest & Summary:** `RUNNER_PASSED`, `FUNCTIONAL_SCENARIOS_PASSED`, `verified_commit == 2d66ef44794de05791602b5688d5cf05a70d9a7c`, `verified_tree == 8654fddb270d16cdeb2b2da2e53857c31c91df3d`, criteria `"1"`..`"10"` all `"PASS"`, `build_exit=0`, `test_exit=0`, `cleanup_ok=true`, `1 passed; 0 failed` (`6.44s`), Rust `1.85.0 --locked`.
- **Archived Safe Evidence (`docs/development/DEV-22/stream-10/`):**
  - `PREFLIGHT_REVIEW_R1.md`
  - `RUN_SUMMARY_R1.md`
  - `results/functional-02/{CI_RUN_MANIFEST.json,RESULT_SUMMARY.json,functional.stdout.txt}`

---

## 4. Swarm Status, Protected Paths & Deferred Items

- **Swarm `GENEZIS-Platform ROOT + S1-S10`:** `coordinator` + strictly 10 streams `s1`–`s10`; `s2`, `s4`, `s7`, `s8`, `s9`, `s10` executed correction & verification cleanly, `s1`, `s3`, `s5`, `s6` remained `IDLE/waiting`; all 10 streams in `waiting`/`IDLE`, zero subagents or extra streams.
- **Protected paths unchanged:** `docs/d2/v2`, `Cargo.lock`, `vendor`, `main`, `DEV-10`, `DEV-11`, `DEV-21`, and `results/functional-01/**` preserved untouched.
- **Deferred items (preserved without `PASS`):** `F14-01`, `F14-02`, `F17-02` = `DEFERRED_TO_LATER_FUNCTIONAL_TEST`; `F17-01` = `DEFERRED_TO_STANDARD`.
