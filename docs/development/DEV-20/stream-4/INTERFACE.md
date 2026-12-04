# DEV20 S4 final actual API and delivery

Assignment d97fb78e; accepted DEV19 retained; Root canonical eb31077c consumed. Exact peer sources: S1 06b98312, S2 c850fa29, S3 c462f879. Peer files consumed unchanged; Root lib.rs unchanged by S4. All earlier skeleton blockers resolved.

## Current Session / UOW / authority

`command_dispatch::support::COMMAND = "dev20.fixture.support.execute.v1"`. Exact isolated debug/Linux Registry, policy, execution and Dispatcher bridges reuse genuine current Session and the existing locked global MFA aggregate. `MfaState.support` has serde(default) S1 SupportState. S4 `service::apply` orchestrates only actual S1 create/store, S2 policy/read/messages and S3 lifecycle. Mutations persist through existing MFA write/audit/receipt + kernel commit; authorized replays and reads roll back without duplicate mutation. Complete escaped response is bounded to65536 bytes BEFORE write/commit. Exact route input/output64KiB; normal/global limits unchanged.

The existing protected FIRST_OWNER producer in project_team/authority_bridge.rs explicitly grants NEW activated owner roots the eleven S2 catalog ticket actions. Existing stored grants do not grow; role defaults remain empty. Staff obtains explicit child actions only through accepted protected invitation/acceptance/individual grant flows. No fabricated staff actor or role allow.

## Actual client and commands

`support_tickets::demo::DemoApp::from_environment()` uses current UTC display. `from_environment_with_hours(HoursProfile)` is a SERVER constructor; fixed profiles are CurrentUtc, SyntheticFridayAfterHours and UnverifiedStaff. Methods: identities(), project(slot,command), project_with_peer(slot,command,Option<peer_slot>), call(slot,command), rules(slot,command), automation(slot,command). The latter two preserve narrow actual accepted read/PREVIEW regression routes. Existing private Session/account holder is reused throughout.

`call` wraps `{op:"support",command:...}` internally. Closed actual commands:

- `{kind:"create",input:{community_id:"dev20-community",kind:"HELP"|"COMPLAINT"|"APPEAL",body:"plain text",expected_version:1,idempotency_key:"...",restriction_id?:"dev20-own-measure-a"}}`.
- `{kind:"mutate",input:{ticket_id,expected_version,idempotency_key,mutation:{kind:...}}}`. Actual S3 variants: assign{assignee_id,reason_code}, start_review, escalate{target_queue_id,reason_code}, appeal_review{decision:"UPHOLD"|"CHANGE"|"LIFT",reason_code}, resolve{outcome:"ANSWERED"|"UPHELD"|"MODIFY"|"REVOKE",participant_reason}, close, reopen{body}.
- `{kind:"reply",input:{ticket_id,expected_version,idempotency_key,body,visibility?:"PUBLIC"|"STAFF_ONLY"}}`.
- `{kind:"list",view:"OWN"|"QUEUE",queue_id?:"GENERAL"|"ESCALATED",after_id?:"...",limit?:5}`.
- `{kind:"read",ticket_id,view:"OWN"|"QUEUE"}`.
- `{kind:"messages",ticket_id,view,after_version?:0,limit?:1}`.
- `{kind:"history",ticket_id,view,after_version?:0,limit?:5}`.
- `{kind:"assignees",ticket_id,after_id?:"...",limit?:5}`.
- `{kind:"availability",community_id:"dev20-community"}`.

`?` here means an omitted optional JSON field; it is documentation notation, not literal JSON. Create/mutate/reply return detail.mutation = S1 `{receipt:{ticket_id,ticket_version,message_id,...},replayed}`; these are historical receipts, not current ticket projections. Read returns detail.ticket = S2 TicketView, without unbounded messages/history. List/messages/history/assignees return detail.tickets/messages/history/assignees respectively, each `{items,next}`. Assignees items are actual eligible subject IDs. String next resumes via after_id; numeric next via after_version. Every page repeats current S2 visibility. Page limits are1 for messages and1..5 for other pages, rejecting larger requests. S2's own byte budget also remains; no silent record truncation.

CLI example `dev20_support` accepts JSON lines `{slot:0..3,route:"support"|"project"|"rules"|"automation",command:...}`; project optionally accepts peer_slot. It explicitly installs SyntheticFridayAfterHours as the declared deterministic scenario server fixture. No arbitrary request clock/staff/tenant/author/permission flags.

## Finite providers and hours

Actual provider `SupportProviders::fixture(SyntheticRoster,HoursProfile)` is installed from established genuine identities. Config predicates are community_matches, queue_matches and own_measure_id, not authority decisions. S2 current context checks actual current tenant/member before provider resolution; canonical queue identity includes actual tenant + community + queue. Only GENERAL and ESCALATED, no OP_CASE queue or full community registry claim.

Own APPEAL basis selector is dev20-own-measure-a for actual sealed roster.target, dev20-own-measure-b for actual roster.invited; all other/foreign selectors denied. Actual S1 Basis persists source SYNTHETIC_OWN_MEASURE, actual current tenant/community/subject, version1, observed external UNKNOWN and DB observation time. S4 rejects APPEAL topic_resource_id because this finite source confirms only tenant/community/resource=None. Persisted basis remains immutable; no case decision modifies external measure state, Outbox or Telegram.

Availability returns detail.availability with policy_version1, window_state and required nullable time_zone/next_window_start. Canonical Mon–Fri[07:00,15:00)UTC; OPEN next=null; CLOSED next actual UTC start with Z. S2 staff_available checks active same-tenant staff with current required grant lineage; ordinary applicant needs support.availability, not assign rights. Unverified staff yields UNAVAILABLE/next=null even inside hours; known fixed UTC zone stays UTC. Current staffing is still a declared synthetic schedule/profile, no live operational assignment/SLA promise.

SyntheticFridayAfterHours fixes DISPLAY only to2026-12-04T16:00:00Z, giving next2026-12-07T07:00:00Z. Session/auth, CAS, admission and seven-day reopen use actual DB clock, never display fixture. Ticket admission does not depend on hours.

## Actual verification

Compiled source4b4f5e90bc60af70d615826d41e03036f8a87d88 / treecb8fd1c679802e792a2cb8e4302b9b8bd0a3644b.

- CLI `cargo build -p genezis-runtime --example dev20_support --features dev07-isolated-harness --locked --offline`: PASS,28.57s. Local bounded build log /tmp/s4-dev20-cli-build.log, not published as a full trace.
- Default `cargo check -p genezis-runtime --locked --offline`: PASS,6.62s. Local bounded log /tmp/s4-dev20-default-check.log.
- git diff --check clean. S4 changed payload reviewed for secrets/personal/confidential data; finite synthetic constants and source only. No runtime/scenarios/tests run by S4. S5 alone runs one body on Root exact published Source/tree.

S4 engineering complete; engineering completion is not independent acceptance. Main/frozenD2/deps/old evidence preserved. No GUI/OP/industrial/security/load/full-history expansion, subagents, DEV21 or merge. Four inherited F14/F17 cases remain deferred, none PASS/notDEV20. production_ready=false; achieved_level=NONE.

## Necessary correction after retained negative01

Failed Root Source80964322c2efaa321b811115fe40459282f72481 returned SUPPORT_REGISTRY during constructor setup, before functional markers. The negative remains valid retained evidence; no full-body rerun was done by S4.

Concrete cause: Registry::validate_identity lacked the exact dev20.fixture.support.execute.v1 identity, and CommandDescriptor::validate lacked its exact required PolicySpec::support binding. Compilation cannot execute those constructor validations. Added only those two isolated debug/Linux mappings (three production source lines); strict manifest/version1/Normal/ProtectedMutation/schema/port/policy checks remain. No wildcard/bypass, ticket model, domain guards or S5 expectations changed.

Fix source0bd31d36d1dcaeeff7bccd83dd3b4afde3c8eea2 / tree8707e016d2f77766d82ff128bc631bb986a170f5.

- One necessary constructor check: `cargo test -p genezis-runtime --lib --features dev07-isolated-harness --locked --offline command_dispatch::support::tests::support_registration_constructs_actual_harness -- --exact`: PASS,1 test,324 filtered, no PG/Session/functional scenario; compile30.72s, check0.00s. It constructs the REAL SupportHarness and exercises actual Registry descriptor validation.
- Necessary CLI `cargo build -p genezis-runtime --example dev20_support --features dev07-isolated-harness --locked --offline`: PASS,8.24s.
- diff --check clean; changed payload inspected: exact command constants, finite synthetic constructor-only labels and safe documentation, no secrets/personal/confidential data.

S4 IDLE. Root must publish the new exact integrated Source/tree before S5's necessary same-body confirmation. This constructor PASS does not replace the retained functional FAIL or claim overall functional acceptance. No other tests/runtime/full-history qualification. Main unchanged; production_ready=false; achieved_level=NONE.
