# DEV-08 remaining work allocation — 2026-12-03

Owner authorized redistribution among the five existing engineering streams.
No additional AI sessions, subagents or independent reviewers are created.

The first completed read-only owner inputs are attributed to S5 source
9c5694964d8522b8a6d6f32315897dc99efda047, not a final integrated execution.
Chief integration c5b3f23c23ef580f1222bb7b45234ef87b771b2d contains later
S5 fa9a6fe9f3aff095b0c66e4d180d86ff6610afb4: lost-ACK authorized replay
and actual execution of two feature-only ordinary tests are already implemented.
Do not treat their absence in the older reading as a current source defect.

| Existing stream | Bounded remaining engineering task | Physical output ownership |
| --- | --- | --- |
| S1 | Exact feature-test inputs; safe operation timing patch proposal | New stream-1 documents and patch only |
| S2 | External control launch plan and workflow/source/control identity | New stream-2 document only |
| S3 | Idempotency assertions; full replay-state equality and exact error-status patch proposal | New stream-3 documents and patch only |
| S4 | Audit/commit assertions; bounded cleanup observation and pre-replay snapshot patch proposal | New stream-4 documents and patch only |
| S5 | Publish existing actual native evidence and finish qualification wrapper/workflow/control inputs | Existing S5 source ownership unchanged |
| Chief | Resolve findings against latest bytes, apply accepted proposals without concurrent foreign edits, integrate, freeze, qualify, verify and deliver | Existing Chief ownership |

Patch proposals do not transfer ownership or grant execution PASS. Apply them
only after S5 publishes its checkpoint and stops editing the affected paths;
check applicability against latest blobs and retain attribution. No duplicate
test execution is assigned to these preparation tasks. One full integrated
locked qualification follows final source/control freeze.

Concrete checks before freeze: full six-table replay/refusal immutability;
exact commit knowledge for typed errors; bounded operation/cleanup observation.
Existing successful targeted evidence stays historical and is not relabeled
as final-source qualification. Timing evidence must distinguish operation time
from container setup and must not claim that a stage executed without evidence.

Progress remains 71.25% until actual results are verified (S1/S2/S3/S4/S5:
65/90/65/90/35). Main and frozen D2 are unchanged. No deployment, DEV-09,
intermediate main merge or audit-2 is authorized by this allocation.
