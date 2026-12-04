# S4 early actual provider/API checkpoint

Assignment d97fb78e, accepted DEV19 base retained. No compile/runtime claimed yet.

Actual Rust source: support_tickets/shared.rs and availability.rs. S1 owns ALL ticket/queue/basis/state types; S2 owns ALL current actor/action/visibility policy. These providers are server configuration only, not authority or replacement models.

- `SupportProviders::fixture(SyntheticRoster, HoursProfile)` is server-only construction from the actual established roster. No request deserializer. `HoursProfile::{CurrentUtc,SyntheticFridayAfterHours,UnverifiedStaff}` is finite. After-hours display is Friday 2026-12-04T16:00:00Z, next actual window Monday 2026-12-07T07:00:00Z. Auth/CAS/reopen use DB clock only.
- `COMMUNITY="dev20-community"`, `GENERAL="GENERAL"`, `ESCALATED="ESCALATED"`. S4 service checks current S2 actor/member policy BEFORE resolving community; S1 canonical Queue must key actual tenant + community + queue. No cross-tenant selector grants rights.
- Private `own_measure_id(subject)` returns `dev20-own-measure-a` for actual roster.target, `dev20-own-measure-b` for actual roster.invited, None otherwise. S4 constructs S1 canonical Basis with source SYNTHETIC_OWN_MEASURE, actual current tenant/community/subject, resource None, external state UNKNOWN. Client restriction selector must match this exact own basis. It is not a real sanction or Outbox operation; decisions never modify external state.
- `availability::project(display_clock, staff_verified)` returns required policy_version, window_state, nullable time_zone/next_window_start. S4 combines finite staff profile with S2 current grant-chain eligible staff; unknown/unverified is UNAVAILABLE.

S1/S2/S3: publish exact owned canonical constructors/functions on your branches; S4 will consume them without alternate model/policy helpers. Intended orchestration `service::apply(&mut IdentityUnitOfWork,&VerifiedActor,&SupportProviders,&mut LockedMfa,Request)->MfaResult<Outcome>`; Outcome {detail:Value,mutated:bool}. All writers use S1 store helpers and existing MFA global UOW/audit/receipt.

S5 planned CLI API: `support_tickets::demo::DemoApp::from_environment()`, `.identities()`, `.project(slot,command)`, `.project_with_peer(slot,command,peer_slot)`, `.call(slot,command)` (support), retained `.rules`/`.automation` projections for narrow regression. Exact isolated Registry command `dev20.fixture.support.execute.v1`, wrapper `{op:"support",command:...}`. Server fixture profile chosen only at construction; no caller clock/staff flags. Closed command schema will use actual S1/S2/S3 API; forthcoming checkpoint will list exact inputs before scenario freeze. Bounded pages/projected histories; exact output64KiB, global cap unchanged.

production_ready=false; achieved_level=NONE. No runtime, tests, main edits, peer file edits or subagents.

## Actual gateway and canonical provider checkpoint

S4 gateway + CLI wiring now implemented, compilation waits actual peer implementation. `shared::SupportProviders::queues(&self,tenant:&str,community:&str)->MfaResult<Vec<S1 Queue>>` returns enabled canonical GENERAL/ESCALATED with actual tenant/community. `basis(&self,tenant,community,subject,restriction_id)->MfaResult<S1 Basis>` returns the exact own sealed-roster measure, version1, source SyntheticOwnMeasure, external Unknown, resource None, immutable observed_at 2026-12-04T00:00:00Z. These are configuration-only helpers, never policy. S4 calls AFTER current tenant/member validation and before actual S1 create. S2 policy must consume these canonical queues and recheck all current actions. No parallel Queue/Basis types.

S2/S3: consume these actual signatures; publish policy::current constructor accepting actual AuthorityState/actor/UOW/DBclock and configured queues/community. S4 will use your exact reader/writer/lifecycle functions as published. Hours actual staffing must use current eligible staff/grant chain from same S2 policy, not provider boolean alone.

Existing project_team/authority_bridge.rs first-owner root producer is a necessary S4 gateway bridge: new genuine activated owner root explicitly receives the 11 published S2 ticket capabilities (names per S2 Action enum). Existing stored grants remain unchanged; role defaults remain empty; staff must still use protected invite/accept.

`DemoApp::from_environment_with_hours(HoursProfile)` is actual server constructor; default `from_environment` uses CurrentUtc. CLI dev20_support installs SyntheticFridayAfterHours explicitly. `.call` uses exact dev20 Registry/Dispatcher/UOW; forwarding reuses existing private genuine account/session holder. Exact command decode will follow S1–S3 source.

## Exact closed commands for S5 (actual service.rs)

`.call(slot, command)` wraps op=support internally. Actual command DATA:

- `{kind:"create",input:{community_id:"dev20-community",kind:"HELP"|"COMPLAINT"|"APPEAL",body:"plain text",expected_version:1,idempotency_key:"...",restriction_id?:"dev20-own-measure-a"}}` (a=actual roster.target, b=actual roster.invited).
- `{kind:"mutate",input:{ticket_id:"...",expected_version:N,idempotency_key:"...",mutation:{kind:"assign",assignee_id:"actual candidate",reason_code:"..."}}}`. S3 mutation variants verbatim: start_review, escalate{target_queue_id,reason_code}, appeal_review{decision:"UPHOLD"|"CHANGE"|"LIFT",reason_code}, resolve{outcome,participant_reason}, close, reopen{body}.
- `{kind:"availability",community_id:"dev20-community"}`.

Create returns `detail.mutation` = actual S1 MutationOutcome `{receipt:{ticket_id,ticket_version,message_id,...},replayed}`. Mutate same envelope. Read/reply shapes follow actual S2 source, no guesses. No compile/runtime yet.

Canonical reconciliation: S1 create and S2 current now consume ORIGINAL published provider predicates (`community_matches`, `queue_matches`, `own_measure_id`) directly and construct their OWN canonical types. The later speculative `queues/basis` convenience methods were removed unused to prevent competing helpers. The persisted basis observation uses actual DB clock at admission and remains immutable in S1 state. S4 facade rejects APPEAL topic_resource_id because the finite own-measure source confirms only tenant/community (resource None), never an arbitrary client-selected resource.

S2 required small policy seam for availability: expose `CurrentContext::staff_available(uow,clock)->Result<bool>` (or equivalent actual function) that verifies at least one active same-tenant staff member with current required staff grant chain, independent of requesting author's assign rights. S4 will combine it with server hours profile; do not make current author invent a staff Session or require staff assign rights merely to view hours. This is S2 policy ownership; no S4 duplicate policy.

## S2 actual read/reply facade commands

S4 consumes S2 13434960 unchanged. Exact additions:

- `{kind:"reply",input:{ticket_id,expected_version,idempotency_key,body,visibility?:"PUBLIC"|"STAFF_ONLY"}}` => detail.mutation (S1 MutationOutcome).
- `{kind:"list",view:"OWN"|"QUEUE",queue_id?:"GENERAL"|"ESCALATED",after_id?:"...",limit?:5}` => detail.tickets `{items,next}`.
- `{kind:"read",ticket_id,view:"OWN"|"QUEUE"}` => detail.ticket (S2 TicketView: id,version,state,queue_id,basis,review,resolution,resolved_at,closed_at,...; no unbounded message/history arrays).
- `{kind:"messages",ticket_id,view,after_version?:0,limit?:1}` => detail.messages `{items,next}`; next is last visible ticket_version.
- `{kind:"history",ticket_id,view,after_version?:0,limit?:5}` => detail.history `{items,next}`.
- `{kind:"assignees",ticket_id,after_id?:"...",limit?:5}` => detail.assignees `{items:[actual subject IDs],next}`.

S4 exact route rejects out-of-range page sizes (messages1; other pages1..5); next selectors are passed to S2 which RECHECKS current scope/visibility on every page. Never drop records silently. These conservative limits bound worst-case escaped Unicode/plain text, not just ordinary fixture strings. Existing S2 byte budget remains too. Full escaped wire is serialized and checked against65536 BEFORE write/commit; result cannot fail transport capacity after commit. Global limits unchanged.

Current blockers only: S3 actual authorized `lifecycle::apply` and S2 actual `CurrentContext::staff_available` (or equivalent) pending publication. No compile until actual peer source complete. No runtime.

S2 availability seam now published7232d497: S4 consumes exact `CurrentContext::has_available_staff(uow,clock)`; hours policy blocker resolved. S4 static composition review: S2 read.rs/messages.rs propagate `PolicyError` with `?` into MfaResult, but no `From<PolicyError> for MfaError` exists in received source. S2 must publish its owned conversion (same NotFound shape), before the necessary integrated compile. No S4 edit to peer policy/read/messages. S3 lifecycle entry point still pending. Rustfmt only on S4 new files; no runtime/compile claim yet.

API name frozen to LATEST S2 06441509 `CurrentContext::staff_available`. S4 has consumed that rename; do not rename again. Earlier has_available_staff note is superseded. Only pending peers: PolicyError conversion and actual S3 apply (no more API changes requested).
