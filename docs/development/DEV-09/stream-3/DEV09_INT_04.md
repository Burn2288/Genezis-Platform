# DEV09-INT-04 — earliest Registry denial

DEV09 [████████████████░░░░] 80.5%, Δ0pp. S1 [██████████████████░░] 90% IDLE; S2 [██████████████████░░] 90% IDLE; S3 [██████████████████░░] 90% IDLE after publication; S4 [██████████████████░░] 90% IDLE; S5 [████░░░░░░░░░░░░░░░░] 20% ACTIVE. Peer values are the last Chief PROGRESS snapshot, not independently reassessed. Component correction complete; final qualification/delivery remains with Chief/S5. No independent audit verdict.

## Finding and disposition

The new S3 coupled test `registered_unknown_capability_still_denies_before_any_handler` assumed that a descriptor requiring `unknown.admin` could be registered, then denied by policy admission. Final S1 Registry validates the exact canonical fixture policy tuple during `CommandDescriptor::new` and rejects it with `RegistryError::InvalidDescriptor`. This earlier guard belongs to Registry and must remain enforced.

The exact single-test failure was reproduced on Chief `72cceb1ab65113e25bcee07840db7a6ebd39b170`, tree `2d461b6949888ed46a85b25956d199f48d702faa`: exit101, 0 passed/1 failed/223 filtered, unwrap of InvalidDescriptor at policy.rs:871. Original stdout/stderr/command and hashes are preserved in [failure](evidence/int04/failure/COMMAND.json). No failure was overwritten.

Only this NEW test was renamed to `unknown_capability_is_rejected_by_registry_before_admission` and changed to assert the actual earliest InvalidDescriptor. No descriptor exists to register, select, validate into input, admit, seal or execute, so the handler is unreachable. This witness proves constructor rejection and the resulting control-flow barrier; it does not claim an executed downstream observer/counter measurement. The former downstream observer assertion was unreachable under final Registry. Pure-policy `granted_fixture_does_not_authorize_unknown_requirement_tuples` still exercises policy-source denial directly and is byte-identical.

This corrects the assumed API guard owner/position; it does not relax an expected denial to obtain green tests. Unknown requirements still never grant fixture authority. No bypass constructor, weaker Registry validation, altered production policy, old DEV01–08 test or fixture was introduced. [Exact correction diff](evidence/int04/CORRECTION.diff) and machine-checked byte-identity proofs are recorded in [applicability](evidence/int04/SOURCE_APPLICABILITY.json). Chief owns the root findings register; this owned document supplies its INT04 disposition without editing that file.

## Exact tested composition

Current Chief `6f18dd7625d37376628c7db8bebeebd0e838daad`, tree `90385d9c94ef7aff50c3b80744d4477b713d98c9`, differs from the failing Chief only by the findings record. Existing correction commit `bdd39e1ae9f40aea89bae1223f666085d64bd693`, tree `4c760cb86f58245283bc67eb61082083f9be8599`, was preserved and composed with that Chief.

Stable corrected/tested source: `3c25c4244ec2eec73cad22a9375b0adc6d258938`, tree `194e863c149ff268e151fadb48493d61937e8fc5`. Relative to current Chief its only tracked delta is the single test in policy.rs. No peer source was authored or modified by S3.

S1 owner source `98f014f4595fa6fb10d1b80bb19a9c10b287f8d7`, tree `dcce694df59aeb64ff403fb246fa19e62d21e6ee`; Registry blob `85ac83bf5916aaf09377b09bcf4b92e6c2a17a17` is identical in owner, failing Chief and corrected subject. Source root Git tree and consumed code/config/Cargo inputs are bound in [INPUTS.json](evidence/int04/INPUTS.json) and SOURCE_ROOT_TREE.txt; vendor and frozen D2 are recursively tree-bound.

| Scoped command suffix | Result | Raw command/environment/exits |
| --- | --- | --- |
| `--lib command_dispatch::policy::` | 7 passed, 0 failed, 202 filtered; exit0 | [default](evidence/int04/default/COMMAND.json) |
| `--features dev07-isolated-harness --lib command_dispatch::policy::` | 13 passed, 0 failed, 211 filtered; exit0 | [feature](evidence/int04/isolated/COMMAND.json) |

Both use cargo test --locked -p genezis-runtime on the same stable subject. Warnings remain in raw stderr. Formatting and diff checks exit0; an inspection-time rustfmt invocation lacking RUSTUP_HOME failed to access /home/agent/.rustup and is explicitly retained in CHECKS.json, followed by the successful correctly configured check. No extra unit reruns were needed.

Earlier compose-03 13 passes remain historical evidence for the older Registry4abe composition, not evidence for Registry98f. Prior raw evidence and manifests are unchanged; this new applicability record supersedes only their use for the current composition. Documentation/evidence delivery adds no tested inputs; source remains the exact subject above.

Full regression, native PostgreSQL, CI and old DEV groups were NOT_RUN. No DB/Docker/container/volume/secret resources were provisioned. No main/frozen D2/DEV08 ref mutation, product authority, deployment, DEV10 or audit2. Engineering checks do not imply qualification or independent PASS. achieved_level=NONE; production_ready=false.
