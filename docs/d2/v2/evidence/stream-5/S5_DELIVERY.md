# S5 source-pinned historical review delivery

Status: **CHANGES_REQUIRED**. This completes S5's documentary review of the fixed source set below. It is a historical reviewed cut, **not a review of the later root fdaed34 or subsequent S3/S4 revisions**. Within frozen child artifacts, “current” always means this fixed cut. Expected results were not adjusted to hide source failures.

- S1: `ee3a19d50f74dfa075262dfe023fb70d62880f43`
- S2: `2a81dbc0646182ad1cc8b0e25cb61e8d1942b041`
- S3: `7acb11f7b73805eaa06f368495461db70f12c4cb`
- S4: `6d2d6ad60631ff7bc96a93e3e0f53b43e4bebbae`

All four assigned children completed and froze their payloads: examples, acceptance, levels and trace. Root verified their exact manifest bytes/hashes and all 395 source Git blobs. Runtime NONE / NOT_RUN; implementation NONE; no independent PASS, READY, score increase or merge claim.

The reviewed inventory is 127 public operations, 90 internal product protocols, 1118 actual product fields (1120 retained FIELD IDs), 228 transition rows plus one explicit alias, 232 event catalog entries, 322 composed schema paths and 3903 references. Scope counts overlap and do not measure implemented behavior.

- Product field controls: 6594, zero expectation mismatches; finite schema coverage only.
- Main conformance: 7837 instance checks, 11 diagnostics and 21 mapping/coverage gaps; INCOMPLETE.
- Source vectors: 883, 11 expectation mismatches retained.
- X graph: 118 public nodes, one expected error, seven explicit GAP nodes; 794 schema controls and 41 reviewer continuity/security/receipt predicates, zero unexpected mismatches. No runtime, authority or transaction PASS follows.
- Ops/Custody: 229 material fields; 1439 finite schema controls, zero mismatches. Shapes do not prove legal transitions or custody execution.
- Trace: 304 requirements; 8119 exact references with zero current missing references. Product field/DDL bindings have zero structural errors, not semantic closure.
- Levels: 140 catalog features, 105 accepted product features, 420 level rows, all achieved NONE. Thirty package, 24 gate and 12 weighted-area seeds remain proposals, not independent acceptance.

## Remaining gaps at this historical cut

1. Five literal writers assign seven states outside their stored-state schemas (factor enrollment, consumer application, evaluation plan, migration progress, bootstrap nomination).
2. Privacy completion still rejects RESTORE generations; GLOBAL_OWNER consumer dedup uses a nullable-tenant UNIQUE key.
3. Shared idempotency lacks a deterministic semantic uniqueness/absent-create key; its command_id writer points to the wrong command context.
4. E1 reserve-first prose exists, but phase-specific cost writers and the reservation-free zero-budget terminal receipt/public mapping remain incomplete. Persisted STOPPED itself is valid.
5. Protection episode/fact/generation/quota routing remains incomplete; retired fixed-bucket writer bindings still serve current sliding transitions.
6. BYOB secure intake/custody is specified by S4, but canonical S3 registry/domain/coordinator/write-port adoption is pending at this cut.
7. Explicit approval/parent expiry caps, locale normalization, reminder source anchors and retry contract alignment remain open; preview signing/release activation questions remain qualified review questions.
8. Published fixtures retain 11 unexpected source-vector expectations; event validation retains one mismatch plus duplicate ModerationWindowActive.v1 identity; 23 UX schema snapshots are stale. Generic version/postcondition metadata and source/projection mappings also remain open.

Resolved at this cut: PENDING enrollment and typed WebAuthn producers; FIRST_OWNER atomic owner/session activation; invited-first-factor union; RESOURCE/TENANT quota scope; shared configuration CAS and forwarding; reply result schema; operational persistence/config/trust controller. Prior failures remain history, not present failures. Generic reply metadata still needs correction. The withdrawn fact-uniqueness suspicion is not counted as a defect.

## Reading precedence and provenance

Use this delivery, the four frozen author reviews, CURRENT_EXAMPLE_VALIDATION.md, S3_REVIEW_FINDINGS.csv current_disposition/current_evidence, and current source-pinned acceptance/trace reports for this cut. Earlier S5_DELIVERY content is superseded by this file. CLOSURE_30_SEED.csv, GATES_24_SEED.csv, CURRENT_FINDINGS_PROPOSAL.csv, PROCESS_LEDGER.json, REPRODUCE.md and INTERMEDIATE_PUBLICATION_MANIFEST.json were intermediate drafts with earlier source cuts; their stale source/status statements are historical and are not the final disposition. Their original bytes are retained for provenance. FINAL_ROOT_REVIEW.json and FINAL_PUBLICATION_MANIFEST.json record this publication instead.

No review of the later root was performed in this bounded publication. Re-review that root separately; do not transfer these counts or open findings without checking its exact sources.

Publication is authorized by the delegated D2-R1 owner instruction. Author reviews cover normative documents, read-only parsers and synthetic fixtures. Offline WebAuthn uses known synthetic test scalar1, not a real key. No real credential, private conversation, person/customer data or live deployment evidence is introduced. Root's supplemental signature scan is finite and does not claim universal secret absence.
