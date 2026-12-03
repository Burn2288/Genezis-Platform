# S5 actual interface checkpoint — reporting prototype

Foundation: exact22090ddc578aeaa352983425104dd596c881d1bd from fullH9. Read ENGINEER_PROMPT, OWNERSHIP, API_SEAMS V1, DECISIONS and CRITERIA at that commit. This checkpoint is reporting infrastructure only, not DEV10 qualification. No shared Rust API is invented: S5 owns the integration-test consumer; actual driver Rust imports await exact S4 facade Git API and S1–S3 dependencies. No stub peer files or fabricated trusted context. S5 does not define identity/session implementation types.

## Implemented Python API (stdlib only)

`docs/development/DEV-10/qualification/reporting.py`:

- `RawResult(source, tree, ordinary_counter, isolated_counter, status)` frozen DTO, obtained only by `raw_result(value)` shape/type validation.
- `CollectorManifest(source, tree, status, verified_groups)` frozen COMPACT DTO, returned by `verify_package(root, control, guard)`. It has NO ordinary/isolated counters. A caller needing counters reads and validates the separately addressed raw result. This actual boundary prevents DEV09-INT06 compact/raw confusion.
- `loads(bytes, max_bytes=1MiB, max_depth=128)` rejects duplicate keys/nonfinite/type/UTF8/trailing/nesting/size errors. These bounds apply ONLY to this NEW synthetic metadata profile, never to immutable legacy JSON.
- `safe_path(str)->PurePosixPath`: Git keys are POSIX, filesystem paths use `Path(root).joinpath(*key.parts)`. No historical trace is compared with a current checkout path. No legacy adapter or new historical trace implementation exists in this proto.
- `verify_source(repo, control, workflow_bytes)` checks actual HEAD/tree, Source Git blobs, disk bytes and workflow digest. Root's eventual full control must additionally enforce approved complete input scope and exact executed workflow bytes; synthetic proposal cannot freeze or authorize product CI.
- `run_metadata_cli(mode, control_path, output_path, timeout)` invokes only this proto CLI's synthetic modes. Actual argv/exit/stdout/stderr/duration; timeout124; no arbitrary product argv API.
- `summary(step, exit, error, missing)` exposes fixed-domain step/class and numeric/null exit/count, never error text. `retain_first_failure` preserves primary failure against cleanup/collector errors.
- `publish_partial(root,destination,control,guard)` copies only the exact synthetic finite allowlist, after privacy check; symlink/nonregular/unlisted/private/false-ready/malformed payload yields metadata-only. Fixed diagnostic manifest, source/tree/hashes/missing/primary failure, never READY. Atomic controlled staging. No successful collector accepts partial diagnostics.
- `Guard` redacts/rejects known synthetic private markers, registered raw/JSON/URL/base64 forms, DSNs and private-key material BEFORE persistence/hash/copy. No changed old guard.

`dev10_preflight.py` actual CLI:

```
python3 .../dev10_preflight.py synthetic-build --control CONTROL --output NEW_DIR
python3 .../dev10_preflight.py synthetic-collect --control CONTROL --output EXISTING_DIR
```

The only accepted control status is SYNTHETIC_ONLY_NOT_FROZEN. Product execution is always NOT_RUN; all19 exact A–S rows remain NOT_RUN with no fabricated execution_source or exit0. Success status is SYNTHETIC_METADATA_VERIFIED, not product PASS. Complete/frozen/full-product modes deliberately do not exist yet; Chief must not wire this proto as fullCI qualification.

## Actual synthetic IO profile

Exactly three files: RAW_RESULT.json (raw counters), nested/MANIFEST.json (compact metadata verification receipt), PACKAGE.json (closed hashes and exact A–S NOT_RUN rows). `schema=DEV10_REPORT_PROTO_V1`, Source/tree40hex, program/workflow SHA256, explicit expected counters and finite paths. No generic arbitrary-object nesting or automatic old RESULT normalization. Future immutable legacy result formats remain distinct typed adapter boundaries with byte-preserving raw references.

`preflight_checks.py` calls actual APIs AND actual CLI imports/paths. Linux utility filesystem negatives are separate from portable collect: reporting module never creates FIFO, symlink or platform-specific fixture. Linux selfcheck uses private temporary FIFO/symlink only. Windows Root may run the portable collector; full synthetic filesystem harness is qualified on Linux only. No Path-to-Git native-separator conversion, no WSL requirement for pure DTO/collector code.

## Exact A–S / prerequisites

Authoritative mapping is ENGINEER_PROMPT §6 and `fixtures/criteria.json`; previous provisional letters are superseded in NORMATIVE_PREP/API_PROPOSAL. Product cases are DESIGNED/NOT_RUN. Before any integration driver binding, consume published S4 isolated facade/descriptor/schema/operation mapping, same-primary UOW observer and exact peer commit paths. Native observer must inspect actual identity/provider/session/refresh-use/audit/receipt/idempotency rows and current joins, before/after commit/rollback/lostACK; not asserted booleans. S4 positive path must use same Registry/Dispatcher/policy and real S1/S2/S3 checks. Production missing issuer/current source/key/profile/origin/cookie-name/authority remains denied. No BOOTSTRAP refresh or owner activation fallback.

## Remaining gates (not implemented or passed here)

Full Source10 scope/control/inventory binding; unchanged DEV09 actual-body regression runner under an explicit metadata-only scope adapter if Chief approves; full product collector and A–S semantic observations; safe full-run diagnostic publisher; production workflow; actual locked/native/PG/component/compile-negatives and D10 proof. No ordinary old C3 readonly replay can stand in for changed DEV10 inputs. Existing DEV09 historical labels/counters remain attributed to their original execution. This interface is the requested first checkpoint, not completion of S5.

## Publication-size prerequisite / bounded proposal

H9 already contains94,351,710-byte and80,927,107-byte original legacy RESULT files. Preserve them byte-exact; do not send through new1MiB metadata DTO parser. New actual legacy output growth may cross GitHub's100MiB blob ceiling (50MiB warning); CI artifact storage/quota and extraction/memory/time budgets must be checked separately before expensive CI. Streaming structural-depth/size metadata is retained in the checkpoint evidence, not semantic legacy validation.

No current preserved blob exceeds100MiB, so chunking is NOT currently justified. Proposal: retain large actual raw run outputs in the finite CI artifact and publish small hash/reference proof in Git, without dropping required raw evidence. If Chief requires new raw files in Git and an actual file exceeds the enforced limit, stop for an exact finite chunk/reconstruction proposal. Such a design would reconstruct and verify the ORIGINAL byte sequence BEFORE the unchanged old consumer; never normalize/rewrite legacy JSON. No chunking/redesign or old consumer change is implemented automatically.

achieved_level=NONE; production_ready=false. Existing five streams only, no new AI/subagents/reviewers/sessions/delegation. Source/Control freeze/fullCI/Delivery remain Chief-owned.

## Exact subsequent peer review

After this prototype was checked, implementation branches became available. See PEER_CHECKPOINT_REVIEW.md for exact S1–S4 pins, actual S4 schema/current views, pending callable isolated facade and two precise normative/constraint questions. No peer file was edited; no standalone metadata proof is relabelled as a runtime check. The 58-check reporting receipt is bound to Source2ff4b53a44908edce072808de52b2bdabadf6def/tree8c2ca22714ab1823264b45ecde44e78e5f800e5c; later reporting notes do not change those executed program inputs.

## Full reporting implementation checkpoint

See FULL_REPORTING_INTERFACE.md for the implemented full scope/control/inventory, actual-source metadata adapter, runner/collector, portable reader, workflow and safe failure publisher. It supersedes the earlier remaining-reporting list; native integration/product qualification remain pending. D10INT03/04 are explicitly open at the first full checkpoint, not silently covered by the old proto tests.

Current complete implementation/API and closure handoff: IMPLEMENTATION_HANDOFF.md. Earlier prototype/partial lists remain exact historical checkpoints only.
