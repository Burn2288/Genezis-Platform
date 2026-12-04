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
