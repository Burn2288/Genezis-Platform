# Current cross-review record

Subject refs: S1 architecture2131ff96dce5f742766311982537e431a13d9ee1; S3 interfacea1213d13d6110090381242c4b8e7f57738fe8b47. These are independently fetched branch snapshots. Runtime NOT_RUN.

S1 architecture reviewed artifact ownership, MOD-01…10 ports, same release backend+Mini App, common migrations/config/schema boundary and operational profile. Matches selected daily00UTC/30d/RPO24h/support07–15UTC/RTO4working hours. S4 precise CLI/build/resolver schema supplies the referenced pack. MOD05 owns RuleSpec/detector semantic state; MOD06 owns ledger/reservation/delivery UnitOfWork. Own §13 corrected to this division. No compile-time implementation cycle is prescribed. Final integrated schema/build-reference review remains pending integration.

S3 early interface reviewed privacy TENANT/GLOBAL_OWNER discrimination, RESTORE, LOCAL mutation receipt/EXTERNAL Operation binding, first-factor permit, frozen defaults, migration DRAFT and consumer/evaluation reservation concepts. Semantics compatible at early interface level. Exact API/entity/DDL changes have not been delivered on this pinned early snapshot; S4 cannot close A01…08 merely from the early prose. AUTH_DELTA, RULES_DELTA and SECURITY_STORAGE_DELTA specify required detailed fields/guards.

Required follow-up examples: null/wrong global-owner scope; restored generation ACK with RESTORE consumer; same first permit consumed concurrently; local publish duplicate/new key; partial consumer fan-out; root lease expiry before/after commit; default-policy cross-tenant selector; migration pause/send race. Each must reference physical keys/state and typed postconditions supplied by S3. This list is bounded by audit defects and adjacent state paths.

Remaining integration differences are explicit: S3 canonical bootstrap session/admit/recovery read route names supersede draft control-operation names, enrollment persisted ISSUED, GLOBAL_OWNER uses protected owner_subject_id while public selector omits it. S4 aligns its own normative text and leaves DTO generation with S3. No public system authority can be selected by a client actor-kind value.
