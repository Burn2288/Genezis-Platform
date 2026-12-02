# Current example validation

Current S3 source 45ab28dae4661407bc9e234f85c31c3fdf2977b0; normative S4 cebb159cc75b0bdb80811b357aa56dd73c06d82f. Read-only git archive inputs, JSON Schema 2020-12, Python jsonschema4.26.0 and referencing Registry. Canonical schemas were not changed.

All119 request examples,119 result examples,119 error envelopes,119 semantic-negative request shapes matched canonical schemas. All119 schema-invalid examples were rejected. Real rules.schema.json accepted the valid RuleSpec and rejected five concrete schema-negative cases. NORMATIVE_EXAMPLE_VALIDATION.json records zero failures. Earlier missing-rule and draft-fixture mismatches are historical and resolved in119 source; history retained in Git.

Twelve full multistep traces contain85 canonical public request/result steps and one internal restore barrier. All85 requests and85 results match canonical schemas. Thirty-six positive/negative/concurrent semanticVectors remain NOT_RUN. Current details in FINAL_MULTISTEP_VALIDATION.md; authority, CAS, approvals, proof binding, external UNKNOWN and watermarks are explicit specification assertions rather than executed business results.

Field fixture validation now covers601 fields and3414 cases; see FIELD_VALIDATION.md. Material owner decisions remain integration boundaries in EXAMPLE_GAPS.csv. Historical candidate-*.schema.json are labelled provisional history; canonical schema authority is S3 plus actual S4 rules. No live endpoint or product handler executed.

Final source set: S3 45ab28dae4661407bc9e234f85c31c3fdf2977b0; S4 cebb159cc75b0bdb80811b357aa56dd73c06d82f; S2 cf07a6bedb49acaf301ff8e101beb5ea234ab0fe; S1 candidate937782b as integrated in S3. S2 FINAL_REVIEW_119 read and current119 sync confirmed by integrator comparison (238 definitions, zero stale). No S2 sync gap remains in this pass.

LATEST488e12597b1e48b20ceaf2d0082bf25ee772103f:119public operations,610entity fields,34typed internal protocols. Conformance119request/result/error/semanticrequest/invalid all expected;85multistep pairs match.610field3468cases(1315valid2153rejected),zero blocked.134server field equalities and2typed client transforms reviewed in FIELD136_REVIEW.md. CR05 frozen rules_version explicitly supplied, never inferred from current form. Previous601field counts are historical.

FINAL2FP9bd618c257bc6da377f98e082ac0a4ecac73a1f4/S4c5a39782dd0a82cd45546259b5d85c46d74b3cf0 supersedes previous counts.630fields1369valid2230invalid=3599,218schemas+1rules/1433refs,119conformance allmatched,85step pairs,10valid2invalidprivacycheckpointvectors. See FINAL_2FP_REVIEW.md and FINAL_2FP_VALIDATION.json. RuntimeNOT_RUN.
