# Exact report-only applicability split

Bounded correction to S5 source preparation e762161. Final qualification remains NOT_AUTHORIZED on the changing source. No fields/acceptance/levels/history regenerated. This update changes only owned selection/checker/controls/evidence. Zero AI children, additional sessions or reviewers. Runtime/live/SQL/crypto/deploy/main NOT_RUN; achieved NONE; independent PASS and overall READY not assigned.

The chief identified a real conservative-selection defect: root JSON globs and the chief evidence directory included delivery MANIFEST/MI and future output reports. The previous unchanged-discovery rule would therefore reject legitimate final packaging/report-only changes. This correction does not declare any consumed oracle an output.

## Frozen source policy

RESUME_01_INPUT_SELECTION.json now contains exact non_consumed_outputs rows, each with classification, path, reason, owner, delivery_check and scope. No wildcard, directory exception or inference from the word evidence/report is allowed. Every existing explicitly selected preparation report remains consumed. Scripts, schemas, fixtures and decisions cannot be output-exempted; a path in paths/consumed_oracles cannot be exempted. Changes to the selection/checker itself remain input changes.

Two scopes are separate:

- Semantic qualification: raw Git mode/kind/blob/size/hash for frozen selected inputs and discovery membership. Exact declared outputs are omitted only from this semantic set. Their presence/bytes are still recorded separately as non_consumed_outputs and changed_non_consumed_outputs.
- Delivery packaging: MANIFEST.json and MACHINE_READABLE_INDEX.json belong to actual Y. Chief reruns byte/path/manifest/index checks on Y and uses the whole-Git applicability guard. MF/MI validation on X is never transferred to Y. Source raw-Git proof remains a statement about X, not the entire tree of Y.

Exact reserved S5 final output paths are RESUME_01_FINAL_SOURCE.json, its .base.json/.narratives.json companion outputs, RESUME_01_FINAL_RELATIONS.json, RESUME_01_FINAL_OMISSIONS.json, RESUME_01_FINAL_USED_INPUTS.json and RESUME_01_FINAL_QUALIFICATION.md under evidence/stream-5. Proposed exact chief output slots are evidence/chief/RESUME_01_FINAL_PACKAGING_CHECK.json, RESUME_01_FINAL_APPLICABILITY.json and RESUME_01_FINAL_HANDOFF.md. Chief must accept these names before X or supply exact replacements and freeze the revised policy. This does not authorize any other chief file edit. Root MANIFEST/MI/guard were not edited.

Final validators must not consume these outputs as reports/oracles/fixtures. If a later check needs one as an input, remove the exemption, explicitly classify it as consumed and freeze it before qualification; rerun affected checks. An unlisted report added inside selected discovery still invalidates selected applicability. Unselected/unclassified repository changes remain the responsibility of the additional chief whole-Git guard; this S5 flag alone never proves whole-delivery validity.

The CLI additionally requires actual selection bytes and executed checker bytes to be present in source X's selected Git inputs. Reading an unfrozen selection cannot yield a successful applicability exit, even if it would hide all deltas. Delivery selection changes are also detected because the selection file itself is a frozen input. Environment/dependency hashes remain recorded; environment reuse still requires its own comparison.

## Controls and scope

`test_resume_input_split.py` uses an isolated temporary synthetic Git repository.17 controls cover declared output add/change/delete, packaging metadata change, consumed norm/oracle/helper/selection mutation, new schema discovery, unlisted report addition, combined output+consumed mutation, forbidden consumed-report/script/schema/wildcard exclusions, real CLI source pin success and unfrozen selection rejection. All matched. These controls are checker inputs published before X; their report is explicitly consumed/frozen, not output-exempted.

Reproduce from repository root:

```bash
PYTHONDONTWRITEBYTECODE=1 python docs/d2/v2/evidence/stream-5/checks/test_resume_input_split.py /tmp/s5-input-split-controls.json
```

After chief freezes X containing this checker, selection, controls and actual complete semantic inputs, the selection/checker pin checks must pass. Compare X to delivery Y with the same source selection; only semantic selected-input equality may transfer. Record changed output paths and separately attach fresh Y packaging checks. No full qualification was run in this bounded correction.

The chief's new S4 dependency observation (common.schema.json/session.entity.schema.json changed,13 new mandatory Session fields) is acknowledged as a changed-input dependency, not independently requalified here. Earlier S4 model-shape results must not be silently applied to that new content. Cookie/restore codecs, Campaign inventory, Config/release deltas and S3 fixtures still follow their actual upcoming source/readback. No EOL repair attempted or byte damage inferred from working hashes.
