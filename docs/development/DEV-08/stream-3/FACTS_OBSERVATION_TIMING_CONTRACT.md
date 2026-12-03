# Additional exact facts patch — observation/timing hardening

Engineering proposal only; no independent audit, test/CI/native/collector run or
foreign-file edit. FACTS_OBSERVATION_TIMING.patch applies AFTER accepted
FACTS_STRENGTHENING.patch from b3a462b53b3e779c3c7396eed7bf5e34fe7819a3,
on target docs/development/DEV-08/qualification/dev08_native_facts.py at S5
fa9a6fe9f3aff095b0c66e4d180d86ff6610afb4. Exact preimage SHA256 after first patch:
29287a3ec4ad539cd4f18e18e8c910cbfac1b876c19642b05c16ed967c8cfb29.
The first patch's exact error-status and denied-replay assertions remain intact.
This is an additive patch, not a replacement against the original file.

Consumed S4 proposal: d22ff8f4ffdaf44ea5765127be7be03684fc7676,
stream-4/DRIVER_OBSERVATION.patch. Consumed S1 proposal: bc286a53 (full revision
and input hashes below), stream-1/NATIVE_TIMING.patch and its contract. Neither
proposal is silently treated as already-applied/qualified source. S5 owns applying
and reconciling all three owners' changes and source-defined inventories.

## Observe-only normal replay

For operator_action=observe-only require both
unchanged(control_before,control_after) AND unchanged(control_after,after).
These are full decoded six-table snapshots including identity, immutable time,
expiry, result and linked atomic-set fields. Existing observed-authority equality,
operator-change isolation and G original-receipt/version assertions are preserved.
Compatible with S4's G-original-replay pause_before_group2 and no operator-change
SQL/log. No seed-version case is incorrectly forced read-only. No new runtime API.

## Bounded backend probes

All NEW BACKEND_ABSENCE rows must have exactly attempt,count,
query_timeout_seconds,elapsed_seconds. No compatibility fallback for historical
2-field rows. Require1..60 rows; attempt is exact non-bool int sequence0..n−1;
count non-bool int>=0, intermediate counts strictly positive, final count0. Null
failed-query count is retained by driver for failed packages but cannot pass.

Timeout/elapsed must be finite int/float, rejecting bool, NaN, Infinity and strings.
Cumulative elapsed is nonnegative/nondecreasing and <=5s plus fixed rounding
quantization tolerance2 microseconds. Query timeout strictly>0 and<=1s (no tolerance
on cap), and <=5−previous cumulative elapsed+2us. First previous elapsed is0.
Tolerance is fixed before execution for S4's round(...,6) fields, not scheduling
slack or a retroactive budget extension. Driver's unrounded absolute5s check remains
mandatory; no new assertion makes an over-budget driver run successful.

When timeout<1s, S4's min(1,remaining) implies query-start elapsed≈5−timeout; require
that inferred start is no later than recorded end+2us as an additional clock
consistency check. The previous-elapsed inequality also prevents timeout allocation
exceeding the remaining budget known after the preceding row.

**Evidence limit:** S4 stores query END elapsed, not query START elapsed. For capped
1s queries, exact remaining-at-start cannot be reconstructed from these four fields;
the checker verifies the necessary conservative bound from previous end, while
S4's actual source computes min(1,deadline−monotonic_now) immediately before call.
Do not incorrectly assert timeout<=5−CURRENT end elapsed: a legal query started
with100ms remaining and took50ms may still have allocated100ms. No fictitious
start-time field/query-duration claim is introduced. Exact per-query start witness
would require a separately coordinated driver field; it is not part of this patch.

## Safe execute_fixture timing marker

Read-only facts validation scans stdout lines containing DEV08_UOW_TIMING.
Require exactly ONE full-line marker for L-deadline(mode=deadline) and
L-cancellation(mode=cancellation), and ZERO markers for every other case. Reject
malformed/duplicate/missing/wrong-mode markers, extra fields/prefixes and signed/
noninteger timings. scope must be execute_fixture; bound_us exactly2000000;
unsigned elapsed_us strictly<2000000. Existing precise DeadlineExceeded /
NotAttempted expectations, native exit/no-success, full snapshots and backend
absence checks are NOT replaced by the marker.

S1 starts std::time::Instant after connect/barrier and around the real facade await;
this includes its UoW begin/claim/error/cleanup, excludes TLS/request construction,
and is not a claim backend disappears in2s. Eventual backend disappearance is
separately bounded by the5s observer above. Marker is safe static mode/unsigned
relative time only; no key/request/actor/SQL/secret is exposed. No D2 SLA created.

## New-source/proof rule

Historical raw packages without new fields/markers intentionally fail this new
collector. Never retrofit, synthesize or reattribute them. Keep those source-bound
packages immutable. Apply matching S1 timing/S4 observation/S3 first+additional
facts changes, regenerate exact input/control/output inventory and perform the
owner-authorized final checks on NEW source/proof. This publication does not claim
old raw compatibility or any timing PASS. Failed probe packages remain failures.

Suggested owner tamper controls, not executed here: NaN/bool/negative/backward
elapsed; timeout>1 or>remaining; skipped/duplicate attempt; early0 then another
probe; final nonzero/null count; observe-only changed record/expiry; missing,
duplicate/wrong-mode/bound/at-bound timing marker; unexpected marker in ACK case.
These add to, never replace, existing raw tamper checks.

State: additional exact patch+contract supplied. No product/foreign file touched,
no tests/CI/new agents/sessions; no progress credit or independent PASS. Last local
DEV08 floor10% [██░░░░░░░░░░░░░░░░░░],delta0; S3 prior65%
[█████████████░░░░░░░] with this task COMPLETE. Peer states not reassessed.
Main/D2/old raw unchanged; no DEV09/deployment/merge. Stop after publication.

## Exact proposal input identities

- d22ff8f4ffdaf44ea5765127be7be03684fc7676 `docs/development/DEV-08/stream-4/DRIVER_OBSERVATION.patch`: SHA256 `60a26954468a7623d0bbd2fb459802e997be1a06d9b1d1f7212a07e50f6d08d3`.

- bc286a53253ad9565bb0d50e4bba24c47e6f6d16 `docs/development/DEV-08/stream-1/NATIVE_TIMING.patch`: SHA256 `d8710b7f793e391e8079f769ba1dc7faf233a0e81ad8d1f2562285333404e344`.

- bc286a53253ad9565bb0d50e4bba24c47e6f6d16 `docs/development/DEV-08/stream-1/NATIVE_TIMING_PATCH_CONTRACT.md`: SHA256 `b76d3db7d6a420e89f3c8b719187dba7b9a567f35486fc4c63dd55a50ff179d5`.

- Additional patch SHA256 `c7918a337584d99ccf0bcb472140e635438e3b6884c9aa0169a899e991ed2b8f`.
