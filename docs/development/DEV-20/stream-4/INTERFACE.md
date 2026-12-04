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
