# D2 independent scope / UX / operations review

Subject commit: `3564b6bc4273e6098aec05bdac487e7b91ca189b`.
Subject root: `d2-audit-subject/docs/d2/v1/`.
Reviewer: `/root/d2_scope_ux_ops_audit`, subordinate review forming part of the chief auditor's consolidated audit.
Scope: selected normative-source parity, UX/onboarding/support/entitlements, architecture/build/deployment documentation, three-level acceptance. No product/runtime/live execution. This is not independent confirmation of every row of every machine catalog.

## Confirmed findings

### SCOPE-OPS-01 — Build and run contract does not yet describe the complete project

**Priority P1 for the requested total engineering manifesto; D2-19, with dependencies D2-05/16.**

Evidence:

- `03_ARCHITECTURE.md:7,9`: one Rust workspace/backend artifact plus a separately built static Mini App artifact.
- `decisions/CORE_STRATEGY.md:31–44`: proposed directories `apps/core`, `crates/contracts`, `crates/runtime`, `crates/modules`, `apps/mini-app`, `contract-fixtures`; Rust edition 2024, Linux x86-64, ingress/worker process modes. Line 33 refers to a selected toolchain in the agreed build/runpack; line 44 refers exact versions/system requirements/release details to the operations pack.
- `14_OPERATIONS.md:7`: backend baseline pins Rust, PostgreSQL, Tokio, serde, serde_json, sqlx and rustls. It describes the future lockfile and artifact metadata. Axum/tracing are named in Core strategy but not concretely selected here.
- `14_OPERATIONS.md:9–25`: a small configuration table gives deployment/region/config version, secret references, queue/worker/retry/audit/effects/support settings.
- `14_OPERATIONS.md:27`: prose release sequence says build an artifact, perform a migration, activate, check health/readiness and reopen admission.
- The exact 388-file tree contains no separate build/run/config/release specification; the 218 schemas cover product contracts/data and do not provide a deployment/config schema. This observation concerns the supplied subject, not the unknown historical checkout.
- Original D2 assignment `CHIEF_ENGINEER_PROMPT.txt:142` explicitly requires concrete target structure, dependencies/compatibility, configuration/secrets, future build/start/update/rollback procedures. `15_ACCEPTANCE.md:152` requires an implementable build/config/runbook/rollback/restore/dependency/capacity/budget candidate.

The documents do not choose/specify the Mini App build toolchain and output/serving contract; the executable start/mode/config-loading interface; migration invocation/order/compatibility contract; exact health/readiness interface and expected failure codes; or a complete typed deployment configuration and secret-reference resolver contract. In particular, `apps/mini-app` is an area name, not a reproducible build specification. Naming a lockfile does not define what the clean-room implementer is to put in that build.

**Documentary counterexample:** give two engineers only these documents and a blank checkout. Both may conform to the Rust/Core/module descriptions, yet choose incompatible Mini App toolchains, asset locations, config loaders, migration entry points and health URLs. The specified release procedure cannot decide which build/output/startup combination is the one being accepted. A future implementer still needs a material design step that D2 was asked to resolve.

**Correction:** finish a documentation-only build/run/config package: complete artifact inventory and topology; selected frontend/backend toolchains/dependency coordinates; build inputs and expected outputs; startup modes and interfaces; migration and rollback algorithm; machine-readable config schema including defaults, required values, precedence, hot/static updates and secret-ref resolution; health/readiness/exit semantics; typed deployment inputs and the conditions under which they must be supplied. Include the finite synthetic local contour and target Linux/container interface. Do not invent future lock hashes or write product handlers to satisfy this requirement. Exact generated lock digests are future implementation evidence; the process for generating and checking them must be specified now.

**Acceptance:** independent documentary walk from clean source layout through backend + Mini App build, synthetic boot, migration, health/readiness, upgrade/failure/rollback and artifact provenance. Every invocation/input/output has one canonical definition; no needed stack/loader/interface choice is deferred to unwritten design. Live provider names, real credentials and actual operators remain deployment inputs rather than fabricated document values.

### SCOPE-OPS-02 — The alleged common operations profile still has contradictory backup and support targets

**Priority P2 requiring correction before a single executable/documentary acceptance profile can be adopted; D2-03/19/20.**

Evidence:

- `14_OPERATIONS.md:42` gives proposed RPO <=1 hour and RTO <=4 hours of the daytime window.
- `14_OPERATIONS.md:58` prescribes an hourly encrypted snapshot, rolling retention 30 days.
- `14_OPERATIONS.md:81` explicitly says the shared proposed capacity profile supersedes the initial one-Tenant example, includes RPO1h, and sets support 10:00–18:00 in a configured IANA local zone. It says initial UTC07:00–15:00 is only a possible conversion and has no independent authority.
- `decisions/DESIGN_CANDIDATE.md:13,36` instead specifies RPO24h, daily encrypted snapshot, support 07:00–15:00 UTC Monday–Friday; section 36 calls that the common Q-20 candidate.
- `decisions/OWNER_DECISION_PACKET.md:23` reaffirms `C-INTEGRATED-1`: daily backup/RPO24h and support UTC07:00–15:00.

These are not merely two explicitly selectable alternatives. Both sides claim current/common authority. I found no explicit final instruction making `14_OPERATIONS.md:81` historical or replacing its opposite assertion about the UTC window.

**Counterexamples:** daily copy at 00:00 UTC and loss at 14:00 permits 14h loss under RPO24h and fails RPO1h. On a weekday at 16:00 UTC with configured IANA zone `UTC`, the 10:00–18:00 local profile is OPEN while the common 07:00–15:00 UTC profile is CLOSED. This changes availability output, alerts, cost/capacity assumptions and restore acceptance.

**Correction:** chief engineer uses newly delegated authority to select the recommended coherent profile and record the exact decision. Normalize `14_OPERATIONS`, the decision register/candidate/packet, support projections, examples, thresholds and future acceptance criteria to one version. State whether RTO measures working recovery duration or elapsed incident time, preserving the accepted daytime/non-24x7 model. Retain prior variants in historical evidence with explicit supersession.

**Acceptance:** one parameter registry referenced by all affected docs; documentary test at support-window boundaries with an explicit zone; backup schedule and chosen RPO agree; one failed restore scenario has one outcome under the chosen profile; no remaining canonical prose asserts the incompatible profile as current.

## Editorial/current-authority observation (not a separate product blocker)

`15_ACCEPTANCE.md:3` still opens with `PARTIAL_CANDIDATE_FOR_CROSS_REVIEW` and states S5-04 awaits W3 while final handoff presents completed integration. `05_UX.md` retains multiple older pending-S4/pending-schema passages, but **does** explicitly supersede them at lines 67–71 and 95–107. Do not reopen old profile/DTO findings just because the historical examples remain. For the requested final polished manual, put one current normative layer up front and clearly segregate history; this reduces the risk that an implementer follows the first obsolete table. Verify resulting links and preserve commit history.

## Positives and source parity checked

- `01_MANIFEST.md` preserves BYOB, CORE FIRST, 10 logical Rust modules, purpose-bound operational identity, optional Profile/Handle, strong auth, bounded rules and separation of local and external states.
- The minimum accepted product is not expanded automatically to all market options. Catalog scope and normative status are separate; three-level matrix entries remain `NONE` rather than claiming software exists.
- Tickets and freemium remain in the accepted product scope; billing/payment activation is not silently introduced. Support decisions are separate from Telegram effects, and operation status remains visible.
- UX documents preserve new audience verification, own-community onboarding, optional public profile, UNKNOWN external result and explicit no-resend recovery; source/observed traffic evidence are distinct.
- UX has a final explicit 119-operation binding and handles factor enrollment/browser receipt/proof distinction, deletion visibility versus cleanup state, independent approvals/JIT and internal-only actions.
- `14_OPERATIONS` contains meaningful queue admission atomicity, safe restore prerequisites, revoke/privacy watermarks, secret-reference custody, bounded operational metrics and budget arithmetic. The issue is the remaining specification completeness/consistency, not absence of operations work.
- Checked selected primary source files under `extracted/GENEZIS_DEV_HANDOFF_2026-11-20/90_HISTORICAL_DOCS_FROM_GIT/`, including owner direction, product scope, operations and local-development requirements; also supplied supplement. Did not claim a new independent reading of all 211 archive files. Primary legacy local Windows workflow must not override the current explicit cloud/documentation workflow.

## Delegated decisions and real external facts

The latest owner instruction permits the chief engineer to select recommended documented decisions within existing constraints and pass working publication confirmations to streams. No renewed owner confirmation is needed merely because a numeric/design candidate still says PROPOSED. Record delegation, chosen variant, rationale, source, impact and authority; update dependent artifacts.

The delegation cannot manufacture a named human approver/maintainer, legal/operator identity, provider/region actually purchased, access to the historical checkout, real credentials/domain or measured live capacity. Specify these as typed deployment inputs with validation/fill-by gates. Their absence need not keep an otherwise complete architectural contract eternally OPEN; actual selection/availability/evidence belongs to the separately authorized launch/implementation step. The command to begin development remains explicitly reserved to the owner.

## Suggested weighted-area stages

| Area | Suggested stage | Basis / bound |
| --- | --- | --- |
| DOC-01 normative scope | 0.75 | Substantial current normative/catalog/decision candidate; delegation and canonical closure still need reconciliation. |
| DOC-02 architecture | 0.75 | Concrete ownership, ports, transactional/coordinator model and composition layout; complete packaging/run interfaces unfinished. |
| DOC-09 UX | 0.75 | Role journeys plus canonical 119-operation mapping; this review did not independently validate every screen/field semantic chain. |
| DOC-11 build/operations | 0.50 | Meaningful operational model and runbooks, but full build/run/config contract and one common operational profile are still missing. |
| DOC-12 acceptance/NFR | 0.75 | Finite three-level criteria and explicit future-only evidence; targets depend on resolving profile drift and the remaining consolidated audit findings. |

These are recommendations to the root's consolidated assessment, not separate independent PASS decisions or automatic overall percentages.
