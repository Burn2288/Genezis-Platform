# Seven post-state corrections

Source CURRENT_FINDINGS.csv at fe48559d154c4e8db4e738003be2f037b7d61c59. Responses refer to result definitions in schemas/{operation_id}.schema.json and corresponding COMMAND_CATALOG examples. Request/result schema references and all 113 canonical IDs retained.

| Finding | Result correction | Response |
| --- | --- | --- |
| SEM-STATE-01 | CR-01.binding.disconnect.v1 → DISABLED | RESOLVED; local binding disabled, external Operation independent |
| SEM-STATE-02 | CR-02.session.revoke.v1 → REVOKED | RESOLVED; ACTIVE rejected as successful result |
| SEM-STATE-03 | CR-08.grant.revoke.v1 → REVOKED | RESOLVED; Telegram observation independent |
| SEM-STATE-04 | CR-08.grant.expire.v1 → EXPIRED | RESOLVED; Telegram observation independent |
| SEM-STATE-05 | CR-09.rule.disable.v1 → DISABLED | RESOLVED; DRAFT rejected as successful result |
| SEM-STATE-06 | CR-12.capability.revoke.v1 → REVOKED | RESOLVED; arbitrary string rejected |
| SEM-STATE-07 | CR-15.profile.delete.v1 → DELETION_PENDING | RESOLVED; public fields empty. ST-033 records admission, ST-034 alone confirms purge as DELETED |

Each affected result schema uses a state const. Existing-record mutation examples increment expected_version=1 to committed version=2. Request-relative version arithmetic is a semantic contract: standalone JSON Schema cannot compare two separate documents. Replay returns the original committed revision after visibility recheck without another increment. No external UNKNOWN is represented as the local post-state.

POST_STATE_VECTORS.json retains seven positive and seven previous impossible result examples. Direct JSON Schema validation accepted all seven positives and rejected all seven negatives. Six request/result CAS increment assertions passed. All 167 schema documents passed meta-schema checks. Runtime outcomes remain NOT_RUN. This correction requires no normative S4 schema. External rules dependency remains open. No child process launched for this correction.
