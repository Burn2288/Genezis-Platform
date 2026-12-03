# S5 implemented qualification API — ongoing full implementation

Approved seams d2fb5360, actual scope guard adapter implemented and metadata-checked
at source cd69f0aae27726b1ccf402de8825f5c1a2653e4a /
afab0759c77087dfa1c6a44b4c3aea43b4ea30b2. ADAPTER_EVIDENCE.json is actual check
output; source/tree and consumed adapter/guard/old module hashes are explicit.
No native/product/fullCI qualification is claimed by this checkpoint.

## Explicit DEV09 adapter

qualification/dev09_dev08_adapter.py:
- receipt(repo:Path,source:str)->dict: exact adapter/guard/old-module hashes,
  current new source/tree, replaced_callable=source_tree.
- load(repo,source)->(modules,receipt): import unchanged dev08_common,
  dev08_control_proposal, dev08_run and dev08_collect; replace ONLY each module's
  copied source_tree callable. No file patch, AST patch or run/native/semantic
  override. Verify original pin bytes first and own committed adapter bytes.
- propose(repo,source,default,feature,default_ignored,feature_ignored): unchanged
  old proposal logic with the new guard, returns truthful new-source child binding
  and explicit adapter receipt.
- collect(repo,output,binding): original full DEV08 collector with the new guard.
- CLI `run --repo ... --binding ... --output ... --qualification-authorized`
  invokes original dev08_run.main on actual current new source, not historical X8.
  CLI `collect` invokes original dev08_collect.validate.

qualification/dev09_common.source_tree(repo,source): actual HEAD equality,
H8 ancestry, full H8 path/mode/type/blob preservation (only Chief append-only
AGENTS/lib exports may change), stage-specific regular additions, D2 equality,
external control exclusion and old accepted byte pins. Original old07 run.py
lines28–36 has actualHEAD/tree/D2/ancestry/exactprogram guards, no stage-path
allowlist. No other old guard has been overridden. ADAPTER_CHECK checks all old
module globals: ONLY source_tree reference changes, execution/semantics identical.
Seven negative metadata guard probes rejected; no full run was launched.

## Implementation continues

A–R21 preparatory designs and metadata-only framework from2503a81b remain partial.
Actual native test/driver, semantic collector, binding/runner completion, workflow,
negative compile probes and tamper controls are in progress. Waiting on actual
S2 closed fixture facade and S4 complete handler/bridge exact signatures to bind
native imports, not a new approval request. Echo+distinct extension are READ;
protected selected identities are actual dev08.fixture.create/update.v1,version1.
A58 scoped-read/direct-send negatives remain mandatory. No fake product authority.

Only S5 paths edited; Chief assignment docs merged as published3f1b66e8. No
subagents/new sessions/delegation/main/merge/deployment/DEV10/audit2.

## Active native integration requests after peer checkpoints 4abe9c74/1c582183/831355d8

S5 consumes actual S2 FixtureHarness::new/dispatch_read/dispatch_mutation and
FixturePolicyScenario/Change/Source, public CommandKey selector constructors.
S4 request/result layouts are consumed verbatim, not the superseded alias plan.

Concrete finite facade gaps for complete A58/A–R raw evidence (Chief coordinate
S2/S4; S5 does not edit their files):
- Actual read/SQL/effect counters from S4 handler entry, scoped-read view and egress
  attempts, observable through closed S2 facade. ExecutionEntered alone is NOT
  handler invocation. No caller-supplied counter or success flag.
- Registry deterministic fingerprint/generation/count in the closed harness;
  finite duplicate candidate, failed atomic generation activation, reserved lane,
  old-snapshot/current-revoke probes. Trusted constructors stay crate-private.
- Finite post-admission revoke/input-mismatch/descriptor-mismatch probes using
  actual S3 sealed invocation; external integration target cannot manufacture those
  private tokens and must not get an unchecked public constructor to do so.
- A58 scoped-read and direct-send access-negative probes must be attributable to
  forbidden APIs; public test observation cannot grant global SQL or transport.
- S4 factory/ExecutionPorts/CheckedOutput names in actual831355d8 still differ
  from S2 1c582183 consumers; source owners coordinate these before native build.

New native fixtures contain40 explicit design cases, all NOT_RUN until actual
native target evidence. Source-defined inventory/discovery and push-triggered
external-control workflow are implemented in the next S5 source checkpoint.
Do not freeze/run this evolving source as a completed qualification package yet.

## Actual native implementation and execution — ongoing final composition

New target crates/runtime/tests/dev09_dispatch_real.rs now uses the ACTUAL S2
finite facade (a672ed88), S1 Registry metadata, S3 finite source and S4 schemas/
bridge. No fabricated peer types/imports. New Native driver uses unchanged accepted
PG environment/observer/ACK relay as explicit infrastructure, its own UID10001
wrapper and independent checker. Source cases now43; all original42 actually
passed at fc9fb545e5213f20dc2d8694699852f5783fd4f7 /e9f10f8b84a2942d90e09551b4e0871be6abe712.
Separate post-COMMIT case actually passed at cb698339f4246d7b3b5b22e8f4811b1974c3ed3f.
Raw packages are preserved separately in evidence/native-attempt-02 and03;
SOURCE_APPLICABILITY files record immutable subjects/checker hashes. No fusion or
relabelling as one later-source package. Both actual cleanups COMPLETE.

New actual PG proof: hold opaque TLS ACK AFTER a real durable COMMIT, independently
observe full SQL rows, trigger only finite S3 Revoke, observe native source transition,
then RELEASE ACK (not drop). S4 returns Forbidden/Confirmed, actual handler calls1,
no wire safe result, while full committed rows remain. ConfirmedFault is NEW owned
controller code; old AckFault/relay/run/native/semantic functions are NOT patched
or replaced. Original lostACK proof independently returns NotConfirmed then fresh
same-key authorized replay. Both paths preserve real PG joins and exact selected
child/version1; audit attribution is via unchanged semantic_claim_id/receipt joins,
not invented command columns in the old audit table.

Compiler negatives actually rejected handler/context/scoped-view/direct-send
access with E0603. Rust privacy checking stops before nonexistent-method resolution;
we do not claim E0599 or accept unrelated missing-import errors. Original checker
assumption failure is retained. Current checker additionally binds diagnostic primary
span to exact fixture line1 and recorded compiler/rlib paths, portable on readback.

Runtime phase evidence includes atomic generation/held snapshot records, true per-
input handler counters, selected tuple/schema refs+SHA/handler/kind/lane, ordered
stages, exact typed denial and closed result shape, independent complete PG snapshots,
payload/expiry/atomic joins and bounded backend absence. Read/refusal paths show no
network connect; scoped read/directsend structural closure has actual compile proof.
Current authority/type/commit checks were strengthened read-only against retained
raw without reexecuting native tests or modifying old expected outcomes.

Remaining before the S5 implementation is ready for Chief freeze: final peer byte
composition, stable four-profile discovery (default/feature/module/native), final
single-source43-case package, new16 native tamper controls +12 package controls
and external-control metadata readback. Full inherited CI remains NOT_RUN until
Chief exact Source/Control freeze. R remains NOT_RUN until actual separate Delivery;
SOURCE_DIFF_VERIFICATION in raw execution is not falsely labelled a Delivery proof.

## Final source implementation and actual checks

The active final interface/qualified pre-freeze subject is Source4cfe01624953fc54ece4f8b19a0123531ecd60fd /
920e2748340ae48f4afa2b8b3bad9e0129978e5c. SOURCE_HANDOFF.md supersedes earlier
ongoing/gap notes above; CONTROL_CONTRACT.md gives the actual schema. No Rust gaps
remain. Final same-source results:43native,57library,19native tamper rejections,
4compiler privacy refusals,13binding metadata negatives; four fresh profiles.
Root package controls are now13 including boolean-exit rejection; actual execution
awaits the complete post-freeze CI package. Old37 are unchanged and separately pinned.
Source collector covers A–Q; R correctly waits for actual separate Delivery. Full
inherited CI was not launched. No audit/production readiness is inferred.
