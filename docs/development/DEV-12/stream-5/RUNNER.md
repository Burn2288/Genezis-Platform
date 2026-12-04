# S5 DEV12 — functional result

S5 complete, IDLE. Engineering functional validation only; independent Chief audit remains separate. production_ready=false; achieved_level=NONE; GUI_NOT_RUN.

Tested source: `ec0ac36651a2a12b96172cdd9f1b969c26c57775`.
Tested tree: `dc8d0bac76930e7188335f41a49de63312bc71fc`.
Actual result: `results/attempt-01/RESULT.json`, original `functional.stdout.txt`, empty `functional.stderr.txt`.

Source composes Chiefc154e1c9 actual S1/S2/S3/S4 implementation and the S5 owned body. ONE necessary runner on a committed clean revision; runner0, locked target build0, actual single body0,1passed/0failed/0ignored,4.93s. All ten criteria PASS. No previous DEV12 product attempt and no full DEV01–11 requalification.

Command (cargo1.85.0 on PATH, cached CARGO_HOME/RUSTUP_HOME):

```sh
python3 docs/development/DEV-12/run_functional.py --run-once --output /tmp/dev12-functional-01 --schema docs/development/DEV-10/migrations/001_isolated_identity_session.sql --schema docs/development/DEV-11/migrations/001_isolated_mfa.sql
```

Verified actual connected journey:

- Four real established Identity/Session fixtures, persisted Owner/Admin/Moderator/Member labels with explicit grants; labels are never authority shortcuts.
- Admin team.read and moderator resource moderation update; authority version increment is read back on a new connection. Missing right, foreign project/resource, project-wide widening of a resource read and role-only Admin access.manage deny without changing stored authority.
- Real DEV11 owner/reviewer factor enrollment; authority snapshot unchanged by enrollment.
- Owner issues a resource-only delegable grant to Admin using actual prepare/prove/independent approve/mutate; missing proof/approval and consumed reuse DENIED without authority change. Admin then actually executes newly granted access.manage.
- Owner Change persists grant version2. Admin delegates only access.manage/that same resource to Member, with genuine Owner peer0 on BOTH prepare and mutate and Owner's independently authenticated factor-backed approval. Member uses this subset; wider delegation and self-escalation deny.
- Owner Revoke with real fresh proof/independent approval commits parent+child revocation together. Subsequent Admin and Member access.manage deny; fresh connection sees REVOKED versions3/2. Every grant mutation advances stored AuthorityState.version; every success checks actual audit receipt/version, Confirmed, one handler and all eight Registry/Dispatcher milestones.
- Minimum touched regression: genuine provider/Identity/Session setup, actual existing MFA factor/proof/approval/one-use lifecycle, same Registry/Dispatcher/UOW, exact unsupported contract version denial. Existing code/tests/results were preserved.

Reused accepted DEV11 Docker/TLS/PG/tmpfs/private fixture exchange/cleanup and64MiB debug worker, without redesign or extra CI. Fresh internal network, no published ports, TLS PG16.8, runtime UID10001, ephemeral synthetic resolver credentials. Private read-only Session-to-subject exchange obtains four actual IDs for the SERVER fixture roster; no domain SQL write/new runtime pool/raw COMMIT. Authority operations use the existing aggregate lock/write/audit/receipt/commit. Containers/network and private temporary material were removed successfully.

Simulations: finite signed synthetic identity provider, synthetic possession credentials/challenges, prepared projects/resources/memberships/explicit root grants and server reviewer roster. No first-project/team creation or production authority. No GUI/MFA-button action or graphical PASS claim; S4 simple demo is separate. Deferred STANDARD/HIGH: real providers, exhaustive security/failure/concurrency/load/operational hardening, broad old qualification and before-external-effect hookup at its roadmap stage. No DEV13/merge/deployment/audit2. Result-only delivery changes do not require a rerun.
