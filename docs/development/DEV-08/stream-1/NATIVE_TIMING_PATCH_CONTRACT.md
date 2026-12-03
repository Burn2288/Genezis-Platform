# S1 native timing patch contract

Input: S5 fa9a6fe9f3aff095b0c66e4d180d86ff6610afb4 / tree35e52ba733073359e314c4ab3c5760e99330f5f3. Target file crates/runtime/tests/dev08_transaction_real.rs, blob2d6cd300621a9a7d984909f8a045dc5f6685cd26, SHA-256 c9585c1a894d131e76050eb345848402f533b5dbcfa23344acd84a59e0da5834. S5 source now executes the two feature-only ordinary tests and adds normal same-key replay after ACK loss; those earlier wiring findings are not restated as unresolved at this revision. No test was rerun by S1.

NATIVE_TIMING.patch is a minimal one-hunk unified diff against that exact file, with normal git apply compatibility. It is supplied for Chief/S5 application AFTER ownership transition, not applied to their source here. No runtime API, outcome DTO or other source file changes. Static git apply --cached --check against the exact S5 tree via a temporary index returned0; no native file was checked out, applied or edited. No compiler/test/CI execution or timing result is claimed.

## Clock and marker

std::time::Instant surrounds the actual execute_fixture await. It excludes request construction, SecretResolver/TLS connect, concurrent connected barrier and Docker startup; includes UoW begin/claim/operation/error handling/terminal cleanup performed before the facade returns. The existing absolute deadline is passed unchanged. Cross-completion branch is unchanged. Normal/ACK/replay output schema and observation(result) are unchanged.

Only the two fixed wait/cancel probes emit a standalone safe line (leading newline avoids the libtest test-name prefix sharing the marker's line):

`DEV08_UOW_TIMING scope=execute_fixture mode=deadline elapsed_us=<unsigned integer> bound_us=2000000`

or the same line with `mode=cancellation`. The mode is selected from static literals, not echoed request text. No key, target, actor, payload, error detail, SQL, credential or case/request ID is printed. DEV08_OUTCOMES remains its existing separate JSON line with no timing fields.

Predetermined proposed upper bound for BOTH probes: elapsed Duration strictly less than2seconds, raw marker elapsed_us<2000000. This is an engineering regression tolerance, not a new D2 SLA or a hard realtime claim: generous scheduling/SQL overhead relative to100ms/50ms, yet clearly below the15s fallback budget and60s sleep. A run exceeding it fails instead of being retrospectively called a timing pass. Chief fixes this bound before qualification freeze; any later justified change is a new versioned input, not silent post-failure relaxation.

The wait probe explicitly requires request budget100ms; cancellation probe explicitly requires the existing15000ms enclosing budget. Both require actual Err(DeadlineExceeded) with CommitStatus::NotAttempted and no safe result. The marker records elapsed even if refusal/bound assertion then fails. No lower bound is asserted: early deadline during BEGIN/claim can legitimately refuse sooner, and caller cannot infer a reached-sleep event. The cancellation50ms timer begins inside the facade after claim; measured total includes that preceding local work. This patch is an operation-return upper-bound check, not proof of exact internal timer scheduling or sleep-stage arrival.

## S5 collector integration to perform in its ownership

For existing L-deadline require exactly one deadline marker; for L-cancellation exactly one cancellation marker; parse the closed unsigned elapsed field and fixed bound, require elapsed_us<2000000 and retain the current exact error/no-success, unchanged atomic-set snapshots and backend absence checks. Reject a missing/duplicate/wrong-mode marker in these cases. Raw stdout bytes and source/control pins must be frozen with the applied patch and matching collector before final X8 execution. No timing PASS comes from this proposed patch or the mere presence of a marker.

This only addresses the observable-operation part of QI-S1-02. It does not promise reached-sleep instrumentation, cancellation specifically during begin/close, backend disappearance by2s, or solve QI-S1-03's observer budget. Server cleanup remains separately bounded eventual release, not synchronous Rust Drop. Real COMMIT ambiguity stays covered by the actual S5 barrier/opaque-TLS relay, not simulated by this patch. No new runtime API or production instrumentation is requested.

Only new stream-1/NATIVE_TIMING.patch and this contract are published. Main/D2/DEV09/deployment unchanged; no foreign source edits, tests, CI, new sessions or subagents. Last confirmed DEV08 floor10% (+0), no additional percent or independent audit verdict asserted. After publication S1 stops this assignment.
