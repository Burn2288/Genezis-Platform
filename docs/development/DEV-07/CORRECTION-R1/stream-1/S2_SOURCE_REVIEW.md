# S1 final S2 consumer source review

Source: 0011dcd93aec800b05454623b50367e4fc64d4d3 / tree 8ebc147ce51930c27fe2482c0bbdb85858dc9bd4, including initial 13403b571ff41d3222e4ddd85396773d11a51853 and the declared-empty-schema correction. Reviewed full inspection.rs diff against X7 47b4d2a5f5d2adaad8f8f586b62a15f5de82e567, retained privilege/marker/phase0 context, and added inspection tests. Composition reasoning uses already reviewed S3 6bf8d6bebbac0a8ee875a210cf694e42f3570454 and startup 5688388389c882044956c8c6b304ea8515d5f76c. Evidence source: 15bc97fc66454afd22a9ba37bdcce2d6e9c4434d.

Result: no actionable finding in final S2 consumer diff. The requested exact-diff review of S2, S3 and startup is now complete for these exact source versions. This does not complete final lifecycle evidence, T08/T10, final corrected integrated qualification or independent audit. S1 authored the historical connection layer; this remains engineering crossreview, not independent audit PASS.

## One scope and unforgeable consumer binding

inspection.rs 775–800 captures opaque scope.binding(), borrows that scope's connection and collects identity/privilege/catalog/marker facts through it. No nested BEGIN, second connection, spawned task, snapshot, lock or fresh deadline is introduced. The enclosing startup timeout owns scope through these awaits; S3 owns the pre-BEGIN fence and readonly RR transaction. CatalogObservation fields are private, without public constructor/Clone/serialization; its base getter is a borrowed observation, not a catalog completeness or authority proof.

Lines 803–816 consume CatalogObservation, reject a mismatched Arc scope identity before using facts, then obtain prefix only from the supplied matching scope. A caller cannot supply an APPLIED/name list or detached prefix. S3's getter returns a scope-borrowed retained proof and rejects absent/expired proof. S2 maps failed proof access to InvalidRequest. The same release/deployment/deadline on another scope does not defeat pointer identity. Actual cross-scope behavior in native composition is not claimed tested by these isolated catalog tests.

## Base failures cannot be erased

observe_identity_privileges (252–281) retains the existing version, database and complete bounded privilege checks. inspect_privileges (284–407) is unchanged in substance: role capabilities/reachability, database/schema ownership/CREATE, runtime relation ownership, protected-object writes, undeclared-schema privileges and executable routines still deny or mark incomplete. Added-object completeness is deferred separately, never assigned as a privilege failure and subsequently cleared.

The eight literal phase0 table specifications and remainder after their generation marker are byte-identical to X7. phase0_exact checks each mandatory public relation uniquely, its ordinary permanent/nonpartitioned/non-RLS kind and full column/constraint/hazard shape. Invalid phase0 prevents marker read. read_marker retains fixed qualified bootstrap_metadata access, cardinality/value/state/timestamp checks, actual source checksum binding and deployment comparison. RestoreLocked remains a denial in startup. Observation limits and query failures return fixed errors, never positive facts.

validate_applied_catalog starts with the actual observation.base and adds only denial state/issues. Its success path does not reset privileges, remove issues, replace deployment/checksum/marker or grant admission. The reviewed startup separately checks base before ledger and checks final issues/profile/identity after physical validation. Therefore a plausible signed catalog does not override a real base/privilege failure. DatabaseInspection::production_admission still returns only DescriptorAuthorityUnavailable.

## Strict physical comparison

collect_catalog records all non-system candidate relations and forbidden extra object categories, with original row bounds plus bounded retained facts and constraint-expression length. Nonordinary relations remain facts and cannot pass expected-table matching. Forbidden extensions/routines/types/operator and other object classes, foreign wrappers/servers, event triggers, publication/subscription and undeclared namespaces remain closed.

Final validation (817–876) requires exact phase0, no forbidden extras and exactly 8 plus applied-effect relation count, then an exact bijection of schema/name. Expected names come only from immutable phase0 specs plus same-scope signed applied effects. Missing, duplicate, unknown and future unapplied relations deny. A same-count name substitution cannot pass. Any effect colliding with phase0 or another effect denies.

applied_table_matches (879 onward) compares ordered names, pg_catalog type, exact type modifier, effective NOT NULL, single inline primary key and exact constraint set. Shared table comparison rejects defaults, identity/generated/dropped columns, nondefault collation, unvalidated/deferred constraints, unsupported foreign-key options, triggers, inheritance, rewrite rules and invalid/unready/unbound indexes. Extra/missing/type/required-field/constraint drift remains closed. S3 alone derives effects using the existing restricted parser; S2 does not execute SQL to infer expected objects.

## Declared empty schemas correction

The 13403b57→0011dcd9 production change removes only the redundant retained namespace list and blanket non-public-namespace veto in is_blank/final validation. collect_catalog still marks any non-public namespace absent from request.schemas as forbidden_extra (524–531). Thus an explicitly declared empty namespace is permitted as before; an undeclared namespace is not.

Declaring a namespace does not authorize objects in it. Every relation still enters the catalog count and exact-bijection check; all signed current effects are public only. Nonrelation objects remain forbidden independently. The fix neither clears any privilege issue nor accepts newly populated declared schemas. Existing standalone exact-eight semantics remain; new startup-scoped recognition alone can recognize signed applied additions.

## Evidence, applicability and remaining work

Read the raw targeted outputs: six inspection tests passed on 13403b57; one declared-empty-schema PG16.8 control passed on 0011dcd9. The latter test checks declared/undeclared blank namespace, phase0 recognition with declared empty schema, persistent Superuser issue and denial after adding a relation to that schema. It uses isolated fixture setup and does not replace actual signed-executor/startup acceptance. No native replay, TLS test, T01 repetition or full CI was run by S1.

Recomputed 40 raw-output hashes and 19 source-input hashes across initial targeted, final targeted and composed-check records. Counts include repeated inputs/outputs across records, not 59 unique files. Old inspection tests are preserved as an exact byte prefix, with additions only; phase0 specifications are unchanged. Evidence record and zero-context exact source diffs are under evidence/stream-1/s2-source-review-01.

The published workspace cargo check exit 0 applies to af99f0c9, whose inspection blob is the older fe552735. Final 0011dcd9 has blob 2fd9006c2fc7be338ce6c28a26d465828e583689. Do not transfer that old composed-check result to final corrected composition. Final source must include this fix and receive mandatory qualification. The scoped final targeted test is evidence for its narrow contract only.

Remaining S1 work: inspect actual S5 T08/T10 raw contention/backend/lock/readonly/cancellation facts, including begin/query/close cancellation and bounded eventual backend disappearance. No synchronous disconnect or completed lifecycle acceptance is assumed. Chief owns startup remainder; no S4 session resumed and no foreign file changed. Main/D2/old control objects remain unchanged; no READY, merge, deployment, DEV08 or achieved level is granted.

Accounting: last Chief-confirmed global 25% (+0), floors S1/S2/S3/historical-S4/S5 30/10/10/10/20%. Requested exact source review is now completed toward S1's assigned 50-point crossreview weight; Chief determines updated confirmed percentage. S1's final 20-point lifecycle evidence remains pending. Both audits remain CORRECTIONS_REQUIRED.
