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
