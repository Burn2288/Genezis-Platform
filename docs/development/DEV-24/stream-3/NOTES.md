# DEV-24 Stream 3 Notes — Session, MFA, Authority, Projects/Teams Forwarding (`Journeys B & C`)

Scope: Wave 1 forwarding of `local_http_access_cookie` (and read-only `bootstrap_subject_id`) across `project_team` -> `byob` -> `event_inbox` -> `effect_outbox` `DemoApp` wrappers, plus DEV-10/11/12/13 entrypoint and assertion guide for `dev24_functional.rs` (`s9`).

---

## 1. Wave 1 Forwarding Surface Implemented (`s3`)

1. `crates/runtime/src/project_team/demo.rs` (`project_team::demo::DemoApp`):
   - `pub fn local_http_access_cookie(&self, slot: usize) -> Option<String>` — returns `self.accounts.get(slot).map(|a| a.access.clone())` for local loopback HTTP worker admission (`POST /internal/worker/admit`, header `X-Worker-Session-Cookie`) without altering cookie redaction or private delivery semantics.
   - `pub fn bootstrap_subject_id(&self, slot: usize) -> Option<String>` — read-only accessor returning `self.accounts.get(slot).map(|a| a.source.reserved_identity_id().to_owned())` without touching `access`.
2. `crates/runtime/src/byob/demo.rs` (`byob::demo::DemoApp`):
   - `pub fn local_http_access_cookie(&self, slot: usize) -> Option<String>` -> `self.project.local_http_access_cookie(slot)`
3. `crates/runtime/src/event_inbox/demo.rs` (`event_inbox::demo::DemoApp`):
   - `pub fn local_http_access_cookie(&self, slot: usize) -> Option<String>` -> `self.byob.local_http_access_cookie(slot)`
4. `crates/runtime/src/effect_outbox/demo.rs` (`effect_outbox::demo::DemoApp`):
   - `pub fn local_http_access_cookie(&self, slot: usize) -> Option<String>` -> `self.events.local_http_access_cookie(slot)`
   - Existing methods `identities`, `project`, `project_with_peer`, `byob`, `intake`, `events`, `call`, and `run` remain unchanged for downstream Wave 1 forwarding by `s6` (`rules`, `rule_automation`), `s7` (`support_tickets`, `op_case`), and `s8` (`privacy`).

### Important Runtime Coupling Notes
- **Slot allocation:** `project_team::demo::DemoApp::from_environment()` bootstraps 4 participants (`slot in 0..4`) via `FixtureAuthority::dev13_participant(slot)` (`provider_subject` `"90001".."90004"`), strictly collision-free with `B23-04` `FixtureAuthority::core_ops_bootstrap_participant(10..=29)` (`"90011".."90030"`).
- **Cookie rotation on session upgrade:** Whenever `project_team::demo::DemoApp::call_with_peer` commits a session transition (such as `activate_owner` rotating the `BOOTSTRAP_RESTRICTED` session into a `STANDARD` owner session), `self.accounts[slot].access` is updated in place (`"private_cookie_rotated": true`). Always call `app.local_http_access_cookie(slot)` **after** `activate_owner` (or any session-rotating call) so `X-Worker-Session-Cookie` carries the active post-rotation MAC cookie.
- **Redaction discipline:** The cookie value returned by `local_http_access_cookie(slot)` is secret authentication material. Never print it to stdout/stderr, never embed it in JSON payloads/logs/artifacts, and include it in test redaction checks.

---

## 2. DEV-10 / DEV-11 / DEV-12 / DEV-13 Entrypoints & Journey B / C Assertions

All `project_team` routes execute through `DemoApp::project(slot, command)` (or `DemoApp::project_with_peer(slot, command, peer_slot)`) targeting `dev13.fixture.project_team.v1` over real TLS PostgreSQL (`dev10_identity.*` + `dev11_mfa.state` / `dev11_mfa.audit`) with server-side MAC cookie authentication.

### Journey B — Bootstrap, Session Upgrade, MFA & First-Owner Activation (`DEV-10` + `DEV-11` + `DEV-13`)
1. **Live `B23-04` Bootstrap Admission (`DEV-10` via `genezis-core serve` `POST /v2/bootstrap/admit`):**
   - Positive (`slot 10`, `admission_source: "valid"`): returns `200` `status: "BOOTSTRAP_CONSUMED"`, `scope_kind: "GLOBAL_OWNER"`, `purpose: "BOOTSTRAP_RESTRICTED"`, `authority_class: "BOOTSTRAP"`, `tenant_authority_created: false`, `op_authority_created: false`, zero raw cookies/secrets in body; persists rows in `dev10_identity.{internal_identity, provider_binding, identity_reservation, session, bootstrap_consume, session_receipt, session_audit}`.
   - Negative: `tampered_signature`, `wrong_audience`, `wrong_reviewer`, `wrong_final_signature`, `op_realm`, `revoked_source`, `tenant_application_wrong_purpose`, `consumed_replay`, and closed readiness barrier (`RESTORE_LOCKED` -> `503 NOT_READY`) each fail closed without creating a `dev10_identity.session`.
2. **Control-Plane Factor Enrollment (`DEV-11`):**
   - `project(0, json!({"kind": "control_enroll", "credential": CONTROL_CRED}))` (default peer slot `1`) and `project_with_peer(3, json!({"kind": "control_enroll", "credential": CONTROL_CRED}), Some(1))` enroll independent reviewer/control factors.
3. **Project Creation & First-Owner MFA Admission (`DEV-11` + `DEV-13`):**
   - `project(0, json!({"kind": "create", "name": "dev24-core-project"}))` creates project in `PendingFirstOwner` (`project_id`).
   - Negative guard: `project(0, json!({"kind": "begin_first", "project_id": project_id}))` before `review_first` is `DENIED`.
   - `project(1, json!({"kind": "review_first", "project_id": project_id}))` (independent reviewer peer slot `0`) issues first-owner admission.
   - `project(0, json!({"kind": "begin_first", "project_id": project_id}))` -> returns `enrollment` + `challenge`.
   - `project(0, json!({"kind": "complete_factor", "enrollment": enrollment, "challenge": challenge, "credential": OWNER_CRED}))` -> activates owner factor `factor_id` (still no owner role yet).
   - `project(0, json!({"kind": "prepare_owner", "project_id": project_id, "enrollment": enrollment}))` (peer slot `3`) -> returns `challenge` + `approval`.
   - `project(0, json!({"kind": "prove_owner", "project_id": project_id, "enrollment": enrollment, "challenge": ch, "factor": factor_id, "credential": OWNER_CRED}))` -> single-use step-up `proof`.
   - `project(3, json!({"kind": "approve", "approval": approval, "factor": reviewer_factor, "credential": CONTROL_CRED}))` -> independent peer approval.
   - Negative guard: `activate_owner` with `proof: null` or `approval: null` or self-approval is `DENIED` with zero state/session mutation.
   - Positive `project(0, json!({"kind": "activate_owner", "project_id": project_id, "enrollment": enrollment, "proof": proof, "approval": approval}))`:
     - Asserts `private_cookie_rotated == true` (session upgraded from `BOOTSTRAP_RESTRICTED` to `STANDARD`), project state becomes `Active`, owner membership and root owner grant are created (`root_grant_id`), and `local_http_access_cookie(0)` now reflects the rotated active session cookie.

### Journey C — Server Authority, Delegated Grants, Team Invitations & Revocations (`DEV-12` + `DEV-13`)
1. **Team Invitation & MFA-Gated Acceptance (`prepare` -> `prove` -> `approve` -> `mutate`):**
   - Owner (`slot 0`) prepares `Mutation::Team { mutation: TeamMutation::Invite { invitation } }` granting bounded `Role::Admin` or `Role::Moderator` + explicit `actions` + `parent_grant_id` + `expected_parent_version` + `expires_at` + `recipient_audience` to `slot 2` (`identities().invited` / participant slot `2` or `3`).
   - Prove step-up (`kind: "prove"`) + independent peer approval (`kind: "approve"`) + execute (`kind: "mutate"`).
   - Negative guards:
     - Escalating beyond parent grant actions or targeting wrong `project_id` / stale `expected_parent_version` fails closed (`DENIED`).
     - Replaying a consumed step-up `proof` or `approval` fails closed (`DENIED`).
     - Invited subject calling `kind: "act"` before completing `begin_invited` + `complete_factor` + `TeamMutation::Accept` is `DENIED`.
   - Invited participant runs `begin_invited { invitation_id, expected_version }` -> `complete_factor` -> `prepare`/`prove`/`approve`/`mutate` with `TeamMutation::Accept { invitation_id, expected_version }` -> membership and delegated grant become `ACTIVE`; `kind: "team"` reflects active member & `kind: "act"` succeeds for granted `(action, scope)` and denies ungranted actions/foreign projects.
2. **Individual Grant Delegation & Revocation (`Mutation::Individual` + `TeamMutation::Exclude`):**
   - Revoking a delegated grant or excluding a member (`TeamMutation::Exclude { membership_id, expected_version }` via `prepare`/`prove`/`approve`/`mutate`) immediately denies subsequent `kind: "act"` calls (`DENIED`) and preserves revocation invariants across DEV-22-R1 post-cold restore (`Journey I`, zero authority resurrection).
3. **Read-Only Inspection:**
   - `project(slot, json!({"kind": "status"}))` and `project(slot, json!({"kind": "team", "project_id": project_id}))` verify current active factors, membership states, grant versions, and zero leaked cookie/secret material.
