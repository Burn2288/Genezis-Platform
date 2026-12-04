# S4 DEV18 early typed input / dependency seam

Base56644f81 over acceptedDEV17 18112735/treee73945d6. Existing five personally,
no subagents. Same Registry/current Session/Authority/BYOB/global MFA UOW; pure
PREVIEW plan DATA only, NEVER effects/Outbox/sends/facts mutation. No main/frozenD2.

ACTUAL shared.rs publishes closed `TrustedInput` (no Deserialize/Clone/public
constructor). S2 evaluator getters: event_id(),tenant_id(),resource_id(),subject_id()
->&str; event_type()->&str; text(),content_type(),fact_kind()->Option<&str>;
fact_count()->Option<u64>; notification_eligible(),is_newcomer(),is_bot()->Option<bool>.
No IO/DB/secret/actor port. S3 plan may read exact current trusted subject/scope via
same getters, never from RuleSpec/JSON overrides. RuleState S1 remains rule data;
S4 stores immutable finite inputs in separate serde(default) InputState under
SAME MFA aggregate/global UOW.

Chosen permitted alternative: explicit finite SERVER synthetic observation
producer, not edits to accepted Inbox model/facts. Creation resolves saved Inbox
source's actual subject/bot/chat/resource and sealed current BYOB context. It then
creates an independent immutable test observation with original source_event_id,
pinned coordinates and fresh ID. No membership snapshot is relabelled as verified
JOIN; JOIN_OBSERVED not produced by this fixture. Existing Inbox is provenance/
regression baseline, not a client authority or a new identity factory.

Finite InputFixture values:
MESSAGE_GREETING: event.type MESSAGE, text "Hello GENEZIS synthetic world",
contentType text, isBot=false, isNewcomer MISSING.
MESSAGE_OTHER: MESSAGE, text "Different synthetic message", contentType text,
isBot=false, isNewcomer MISSING.
MESSAGE_BUDGET: MESSAGE, text4096 ASCII 'a', contentType text, booleans MISSING.
MODERATION_FACT: MODERATION_FACT, fact.kind SYNTHETIC_REVIEW_COUNT,count6,
notificationEligible=true,isNewcomer=false,isBot=false. Explicit numeric/boolean
fixture, NOT actual anti-flood/newcomer detector or historical inference.
MISSING_FIELDS: MESSAGE with absent optional fields. Client selects only fixture
ID + saved Inbox selector; cannot set text/count/subject/tenant/trusted values.

S2 safe regex dependency: S4 alone owns manifests/lock. Plan exact regex=1.12.2
with bounded RegexBuilder engine (no fancy/backtracking); S2 owns all actual caps,
RE2 restrictions, aggregate Budget accounting and evaluation. S4 publishes actual
Cargo lock resolution early; no unrelated packages/updates. Exact S1/S2/S3 runtime
API pending, additive save/read/list/observe/preview facade and dev18_rules CLI.

## Actual regex dependency resolution

Workspace regex exact=1.12.2; runtime uses workspace dependency. Cargo metadata
resolved Cargo.lock: regex1.12.2, regex-automata0.4.19, regex-syntax0.8.12,
aho-corasick1.1.5; existing memchr reused. Diff is only these four NEW packages
plus runtime dependency, no existing package version/checksum changed. Official
installed regex1.12.2 source confirms RegexBuilder size_limit/dfa_size_limit/
nest_limit methods. S2 remains sole engine/cap/accounting editor; defaults alone
are NOT sufficient. No fancy-regex/backtracking engine.

## Final engine selection supersedes dependency proposal

S2 source8ee1050e explicitly selects a metered finite RE2-compatible token-NFA
subset and requests NO dependency. Therefore S4 removed its unused preliminary
regex manifest/lock additions; final Cargo files match accepted DEV17/base56644f81
exactly. No unrelated package changes remain. S2 owns supported/rejected regex
syntax and actual metering; the earlier regex1.12.2 resolution is historical,
not the chosen runtime engine. This follows WORK's allowed bounded-subset option.

Concrete orchestration seam requested from S2: `compile(&ValidatedRule,&mut Budget)
->Result<CompiledRule,EvalError>` then `evaluate(&CompiledRule,&TrustedInput,&mut
Budget)->Result<PreviewPlan,EvalError>` (actual equivalent API names accepted).
S4 save compiles to reject unsupported regex before persisting, WITHOUT building
a MATCH plan (schema16 accepted). Preview resolves saved rules + immutable input,
uses actual S3 Budget for compile+evaluate+plan, finishes before releasing DATA.
No cached results or client budget flags. Batch uses at most16 saved selectors;
whole returned action list is checked against active cap8, never truncated.

Actual API being wired: save {rule_json:STRING} (raw32768byte check BEFORE RuleSpec
parse); read {rule_id,version:positiveJSONinteger}; list {resource_id}; observe
{source_event_id,fixture}; input {input_id}; preview {rules:[{rule_id,version}],
input_id}. Rule selectors derive tenant from genuine current actor; RuleSpec's
scope checked against actual Authority Resource + sealed current BYOB mapping.
Save is immutable-version insert/replay, no full publish/rollback lifecycle.
PREVIEW/read/list rollback their read UOW (no MfaState/audit/receipt mutation).
Only save/observe use existing aggregate write/audit/receipt commit. No facts or
Outbox changes. Body65536 before parse only for exact DEV18 registration; all old
commands retain prior limits. RuleSpec32768 separately before JSON parse.

## Actual callable checkpoint — replaces provisional evaluator names

S2 actual API: validate_compilation(&ValidatedRule,&mut Budget) at save;
evaluate(&ValidatedRule,&TrustedInput,&mut Budget)->bool at preview; S4 then calls
S3 build_plan(actions,matched,SAME Budget), checks aggregate batch cap8 and finishes
Budget BEFORE output. No prepared result/budget flag. S1/S2/S3 source unchanged.

`rules::demo::DemoApp::from_environment().await`; `.call(slot,command).await` uses
actual Session/Registry key dev18.fixture.rules.execute.v1. Actual commands:
- save {rule_json:STRING} -> {rule:{spec,saved_at}}; raw JSON RuleSpec bytes capped
  BEFORE RuleSpec parse. Scope must be actor's real tenant/current saved resource,
  existing Resource-scoped binding.manage policy + current sealed BYOB mapping.
  Immutable ruleId/version replay requires identical spec, no scope rebinding.
- read {rule_id,version:positiveJSONinteger} -> {rule}; list {resource_id}->{rules}.
- observe {source_event_id,fixture:"MESSAGE_GREETING"|"MESSAGE_OTHER"|
  "MESSAGE_BUDGET"|"MODERATION_FACT"|"MISSING_FIELDS"} -> {input,...typed fields}.
  Source is an actual saved nonquarantined Inbox event in this CURRENT resource.
  Input stores original source digest, pinned coordinates, observed provider user,
  fixture and fresh ID. Independent explicit finite observation, no real detector.
- input {input_id} -> saved input + actual finite projected typed fields.
- preview {rules:[{rule_id,version:positiveJSONinteger}],input_id} ->
  {mode:PREVIEW,input_id,tenant_id,resource_id,subject_id,results:[{rule_id,version,
  plan:{matched,actions},budget:{compute_units,allocation_bytes,elapsed_micros}}],
  effects_created:0}. Scope/target come from current saved input; no JSON override.
  max16 selectors; per-rule compile/evaluate/plan uses SAME real10000unit/10ms/
  1MiB Budget. Combined returned MATCH actions cap8, entire failure without prefix.
  Disabled/wrong trigger yields actual nonmatch; missing leaves remain missing.

Only new save/observe commits existing aggregate/audit/receipt. All reads and
PREVIEW explicitly rollback read UOW; existing Inbox facts/Outbox/attempts/counters
and whole persisted aggregate are unchanged. No effect port/auto-send exists.

Demo keeps .project/.project_with_peer/.byob/.intake/.events/.effects/.run for
accepted setup/regression; .call is rules. Simple NEW dev18_rules CLI defaults
route:"rules" and preserves old route names for setup. Original examples untouched.
Trusted DEV13_* DB and DEV14_CUSTODY_ROOT reused. New body/result limit65536 applies
ONLY exact isolated DEV18 registration; old commands retain their existing caps.
Cargo inputs equal accepted base exactly; final engine dependency-free subset.

Actual peer source inputs S1ea763b60, S24d9686d6, S30c820825 and Chief lib wiring.
Locked isolated dev18 example check PASS. Full CLI/default build pending; runtime
NOT_RUN, S5 owns ONE connected test on stable Chief Source. No GUI/fulltrace/bundle.

## Final compiled S4 handoff / IDLE

Callable Source `ed4c28eb812d27a3fd8126cacb40c81f368964cb`, tree
`f2d650ac15f4c40772e6dace54759922e921c1c3`. Locked isolated full CLI build
`cargo build -p genezis-runtime --example dev18_rules --features
 dev07-isolated-harness --locked` PASS; locked default library check PASS.
Both exit0; compiler warnings remain. No new tests/scenarios/runtime/GUI/audits/
fulltrace/bundle publication. S5 owns ONE connected run on Chief exact source.

Final manifests/lock match base56644f81 byte-for-byte; preliminary regex dependency
is removed, actual S2 finite metered engine has no dependency. Published changed
source/docs reviewed/scanned without real secret or personal-data findings.

S4 save/read/list/observe/input/readonly-preview API and CLI complete, IDLE pending
concrete S5 feedback; no compile blocker. Whole-project functional PASS/READY is
not claimed here. Pure engine receives only closed typed field view; current
Session/Authority/Resource/BYOB/source pin checks stay in trusted server wiring.
Finite message/numeric/boolean observations are explicit synthetic fixtures, not
actual join/newcomer/anti-flood detections or client facts. Saved input provenance
and rule versions are immutable. PREVIEW writes no persisted aggregate, facts,
Outbox, attempts, counts or effects; no delivery admission or executor call.
Main578a/frozenD2/prior tests/results/examples preserved; no DEV19/merge.
achieved_level=NONE; production_ready=false. Chief owns final project HANDOFF.
