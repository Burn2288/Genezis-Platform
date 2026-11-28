# Final normative lifecycle review

Sources read: Stream 4 bb6fd7e1859ae65c09a5914e1d195bda63b8f2e6 §12/13 and rules.schema.json, then latest cebb159 §12 precedence (rules unchanged); unified candidate 937782b. This review reconciles accessible normative lifecycle requirements and does not independently validate publication history.

| Area | Concrete disposition |
| --- | --- |
| Approval decision/revoke | Added typed transitions, independent intent-bound decision and revocation fence; no proof issuance implied. |
| JIT approve/revoke | Separate PENDING request, ACTIVE/REJECTED decision, CLOSED case close and REVOKED security action; no automatic tenant access. |
| Recovery decision | PENDING_REVIEW→APPROVED/REJECTED; approval permits reenrollment only; lost OP factor two-reviewer requirement preserved. |
| Factor enrollment | Begin pending, separate trusted completion creates ACTIVE factor atomically. |
| Handle reissue review | Review decision remains COOLDOWN; eligibility still requires elapsed cooldown plus independent approval. |
| Profile deletion | DELETION_PENDING admission with immediate public deny; cleanup completion separate. |
| Proof | ACTIVE→BOUND admission; same bound-operation dispatch validates freshness/epochs without second consumption. |
| Retention and root GC | Receipt7d, operation30d, security90d, cleanup24h, marker minimum37d; root GC also waits replay horizon and terminal descendants. Source privacy can shorten payload lifetime. |

CONT_SEM_08_POSTSTATE_MAP corrected to explicit current choices: project STAGED, binding disconnect DISABLED, transfer target STAGED/source DISABLED, JIT close CLOSED, browser adapter response distinct from consumed handoff, registry atomic ACTIVE generation, restriction apply new version1.

Transitions/events are document specifications and require final exact child-ID check after contracts editor writes the new operations. Runtime NOT_RUN. No commit or child tasks.
