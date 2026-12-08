# DEV-36 Acceptance Criteria & Feature Coverage Matrix (`C01–C10`, `24/24` Features)

- **Features Covered (`24/24`):**
  - Support & OP Handoff (`11`): `FC-SUPPORT-CREATE`, `FC-SUPPORT-LIST`, `FC-SUPPORT-ASSIGN`, `FC-SUPPORT-REPLY`, `FC-SUPPORT-ESCALATE`, `FC-SUPPORT-CLOSE`, `FC-SUPPORT-REOPEN`, `FC-SUPPORT-APPEAL`, `FC-SUPPORT-HOURS`, `FC-DIAG-CASE-LINK`, `FC-OP-JIT`
  - Voluntary Profile & Global Handle (`10`): `FC-PROFILE-CREATE`, `FC-PROFILE-READ`, `FC-PROFILE-UPDATE`, `FC-PROFILE-PUBLISH`, `FC-PROFILE-WITHDRAW`, `FC-PROFILE-DELETE`, `FC-HANDLE-AVAILABILITY`, `FC-HANDLE-CLAIM`, `FC-HANDLE-RELEASE`, `FC-HANDLE-REISSUE`
  - Freemium Plans & Quotas (`3`): `FC-PLAN-ENTITLEMENT`, `FC-PLAN-QUOTA`, `FC-PLAN-CHANGE`
- **Required Stdout Tokens (`docs/development/DEV-36/run_functional.py`):**
  - `DEV36_CRITERION_01=PASS` .. `DEV36_CRITERION_10=PASS`
  - `DEV36_PORTAL_MATRIX_JSON={"features":{...24 features...},"support_visibility_isolated":true,"appeal_measure_isolated":true,"op_jit_independent_verified":true,"profile_uid_separated":true,"handle_reissue_generation_verified":true,"plan_downgrade_preserved":true,"entitlement_no_admin_escalation":true,"restart_persisted":true,"scenarios_count":10,"matrix":{...}}`
  - `TELEGRAM_LIVE_GUI_NOT_RUN=true`

| Criterion | Functional & Security Verification Scope | PNG Evidence |
|---|---|---|
| `C01` | Support workspace `/app/support` loads; availability hours (`FC-SUPPORT-HOURS`) & tenant-scoped ticket list (`FC-SUPPORT-LIST`); member/applicant RBAC (`403` on assign/escalate/op-case, `404` on foreign tenant `proj-beta`), plus non-profiled UID access confirmed | `01_support_workspace.png` (`390x844`) |
| `C02` | `FC-SUPPORT-{CREATE,ASSIGN,REPLY,ESCALATE,CLOSE,REOPEN}`: Member creates ticket (`TENANT`); moderator assigns, posts `PUBLIC` + `INTERNAL` replies (`INTERNAL` hidden from member), escalates to `L2_REVIEW`, closes with reason, member reopens via CAS (`expected_version`, `409` stale rejected) | `02_support_lifecycle.png` (`390x844`) |
| `C03` | `FC-SUPPORT-APPEAL`: Member files appeal referencing specific `restriction_id="restr-appeal-1"`; reviewer upholds/modifies ONLY `"restr-appeal-1"` while sibling `"restr-sibling-2"` remains active and unaffected | `03_support_appeal.png` (`390x844`) |
| `C04` | `FC-DIAG-CASE-LINK` & `FC-OP-JIT`: Link redacted diagnostic to ticket (no tenant visibility expansion); OP opens case anchored to `ticket_id`, requests JIT; self-approval rejected `403`; independent `subj-dev25-owner-diag` approves JIT -> OP reads redacted diagnostics; tenant-only caller rejected `403`; revoke closes JIT | `04_op_case_diagnostics.png` (`390x844`) |
| `C05` | `FC-PROFILE-{CREATE,READ,UPDATE,PUBLISH,WITHDRAW,DELETE}`: `/app/profile` shows UID active without profile; opt-in creates private-default profile (`published_fields=[]`), update (`CAS 409`), publish with `COMMUNITY` audience, public lookup (`PUBLIC` vs `COMMUNITY`), withdraw clears public projection preserving UID/handle, delete marks profile terminated (`cache_ack_generation++`, UID still active) | `05_profile_privacy.png` (`390x844`) |
| `C06` | `FC-HANDLE-{AVAILABILITY,CLAIM,RELEASE,REISSUE}`: Availability check (`"@Nova_Handle"` -> normalized `"nova_handle"`) returns availability without disclosing owner; atomic claim (`409` duplicate claim); release -> quarantine blocks naive claim; Step-Up `reissue.review` advances `generation=2`, old `generation=1` lookup fails closed | `06_handle_registry.png` (`390x844`) |
| `C07` | `FC-PLAN-{ENTITLEMENT,QUOTA,CHANGE}` & `SIGTERM` Restart: `/app/plans` enforces `FREE` quota (`403 QUOTA_EXCEEDED` on overflow, zero admin grant from entitlement); Step-Up change `FREE -> PRO` restores quota; downgrade `PRO -> FREE` preserves data & `read`/`support`/`export`/`correction`; survives `SIGTERM` Core restart | `07_plans_entitlements.png` (`390x844`) |
| `C08` | Mobile `320x640` viewport zero horizontal overflow (`scrollWidth <= 320`) & `>= 44px` touch targets across `/app/support`, `/app/profile`, `/app/plans` | `08_mobile_320px.png` (`320x640`) |
| `C09` | Desktop `1280x800` layout, keyboard `Tab` focus & offline limited banner recovery | `09_desktop_portal.png` (`1280x800`) |
| `C10` | Full English locale (`0` Cyrillic / `0` raw keys across `/app/support`, `/app/profile`, `/app/plans`), clean console/assets, `DEV36_PORTAL_MATRIX_JSON` (`24/24` `PASS`) | `10_english_portal.png` (`390x844`) |
