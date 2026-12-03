# S3 DEV09 policy implementation + targeted component evidence

Sole implementation file: crates/runtime/src/command_dispatch/policy.rs.
**S3 source ef7e263cff01d8b4eaad5f9b494d195de1d67406, tree
cdcf9b8ebd4c2ed769ca7a032031fde720fb3c78.** Only owned policy source and own reports
were authored by S3. Other product/check inputs were imported from their actual
owners/Chief, never manually repaired. H8/main/frozenD2/DEV08 remain unchanged.

This component branch contains early peer checkpoints from Chief6dac9642; do not
claim its whole tree is independently qualified. The exact passing composition
is **b4ab6c7e49e90d6f5ce1bc36b80c19a162b947f0, tree
37415d71c144cade7ec8ed2424ffdcf08a7ff66b**, published at dev/dev-09-s3-check.
It consumes S4 execution.rs EXACT blob from12dac1cb32d6e1c7ccedba73be74de9eed7f3dc5,
plus genuine Registry/dispatcher/Chief wiring, with exact S3 policy blob equality.
No peer stubs/extracted module/fabricated SelectedCommand/ValidatedInput used.
All relevant blob/SHA-256/Cargo/schema/API ownership inputs are pinned in
stream-3/evidence/FINAL_COMPONENT_APPLICABILITY.json.

## Implemented mandatory boundary

- Immutable PolicySpec metadata is never authority; exact lane/realm binding,
  resolver/capability/assurance/current-check/allowed-port requirements and stable
  length-framed sorted-port fingerprint material. Two finite synthetic permission
  classes only (read / existing DEV08 mutation), no hardcoded child-policy registry.
  Unknown capability/assurance/port/resolver tuple cannot use granted fixture source.
- Production PolicySource::unavailable always AuthorityUnavailable before handler/DB.
  No client IDs/selectors/bool/JSON/public context constructor or authorization
  callback/trait creates a trusted context. Product/private/secret/bootstrap lanes
  do not inherit one another. Executable CR/private/intake sources stay missing.
- Feature+debug+Linux finite source maps only actual old FixtureScope TenantA or
  GlobalOwnerA and ActorA. Denied/revoked/expired/missing/foreign/wrong-realm/not-ready/
  missing-watermark scenarios fail closed. Explicit wrong-realm scenarios deny on
  ordinary descriptors too, never become a latent grant. No generic identity/PDP.
- admit binds exact retained SelectedCommand snapshot/key identity and S4 opaque
  InputBinding to immutable fixed server context. Token has private fields, no
  Clone/Deserialize/public constructor. Matching source selector is required;
  body scope cannot override the trusted scope or actor.
- revalidate checks same descriptor/child/version/generation/input identity and
  CURRENT retained source state, not the snapshot's old grant. Finite source changes
  revoke/expire/not-ready/remove watermark without regrant. S4 invokes this before
  execution and output; accepted DEV08 itself rechecks actual DB authority on
  protected mutation/replay. No frozen old storage or fabricated product authority.
- S4 still owns post-COMMIT status: policy denial never claims rollback. All public
  context/error diagnostics redacted/fixed; no raw request, actor, key or secret.

## Actual scoped checks

`cargo test --locked -p genezis-runtime --lib command_dispatch::policy::`:
**7passed,0failed,196filtered**, exact final subject above.
Same with `--features dev07-isolated-harness`:
**13passed,0failed,198filtered**. These are13 unique names, with7 also run in default,
not20 independent cases. Full names/raw commands/env/exits/stdout/stderr/hashes are
in evidence/compose-03 and FINAL_COMPONENT_APPLICABILITY.json.

Coverage: exact static requirements/realm mismatch; source unavailable regardless
selector; tenant/global-owner fixed subject; all finite denial states and unsupported
private/intake lanes; redacted diagnostics/stable fingerprint; unknown required
capability/assurance/port rejection; real Registry/input/generation identity checks;
redecoded same bytes cannot reuse token; foreign scope denial; current revoke,
expiry/readiness/watermark after actual admission; and actual S4 execute refuses a
revoked invocation before callback (per-input observer0, precommit statusNone).

The coupled tests create REAL owner RegistryCandidate/SelectedCommand and use real
S4 schema validation, including a valid registered descriptor demanding an unknown
capability. They assert denial and actual callback observer0, rather than fabricating
same-shaped context/permit data. Pure helper tests are distinguished from these.

First real composed attempt at2d728133 exit101 with seven S2/S1→S4 missing-method
errors is preserved in compose-01. Actual S4 owner source12dac1cb resolved those,
not local dummy methods. First valid scoped run compose-02 passed7default/10feature;
then three meaningful new feature coupled guards were added, justifying compose-03.
No old groups/native/fullCI were repeated. rustfmt--check and git diff--check exit0.
Warnings in raw compilation are retained, not hidden or relabeled clean lint checks.

No DB/secret/Docker/container/volume/network resources were provisioned by S3.
The final execution-refusal test uses an in-memory Tokio runtime and read-only
fixture port; actual callback is never invoked. Native PostgreSQL / full locked
qualification are **NOT_RUN by S3** and remain required through S5/Chief before
qualified X9/Delivery/Handoff. No startup/product readiness or independent PASS.

## Integration consumption / progress

IMPLEMENTED_API.md is the exact owner API. S2/S4 consume selected()/context()/
revalidate; fixture source getter remains crate-only. S4 factory_read/mutation
requirements align actual port IDs. No further source placeholder/dummy success.
Current component work is ready for Chief/S5 consumption and assigned integration
fixes. Actual package qualification/final integrated delivery are remaining work,
not an organizational permission gate. Baseline/input hashes and failures supplied.

Local S3 weights proposed before implementation:10review/seams+55implementation+
25meaningful coupled checks=90% [██████████████████░░], offered to Chief for acceptance;
final integrated delivery10 remains pending. Overall DEV09 last locally confirmed0%
[░░░░░░░░░░░░░░░░░░░░],delta0: Chief alone aggregates20%policy and other stream
weights. S1/S2/S4/S5 current progress not reassessed. S3 ACTIVE for concrete integration
fixes; no new agents/sessions/reviewers, main/merge/deployment/production/DEV10/audit2.
achieved_level=NONE;production_ready=false.

## DEV09-INT-04 applicability correction

The earlier description of a *valid registered unknown-capability descriptor* and
its downstream observer0 applies only to the older Registry composition. Final
Registry98f rejects that descriptor at construction. The new witness now asserts
the earliest InvalidDescriptor, with no possible downstream admission/handler.
Pure-policy unknown-requirement denials and production policy are unchanged.
See [INT04 disposition and exact subjects](DEV09_INT_04.md) and its additive raw
failure/default7/feature13 evidence. Overall80.5%,delta0; S390%,IDLE following
publication. Chief/S5 still own final qualification; no independent PASS.
