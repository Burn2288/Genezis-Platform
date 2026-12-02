#!/usr/bin/env python3
"""Reproduce D2 document-schema counterexamples; never runs product code.

Usage: python d2_auth_counterexamples.py /path/to/docs/d2/v1
Requires the Python jsonschema package.
"""
import argparse
import csv
import json
from pathlib import Path

from jsonschema import Draft202012Validator


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="Directory containing COMMAND_CATALOG.json and schemas/")
    args = parser.parse_args()
    root = args.root.resolve()

    def read_json(path):
        return json.loads((root / path).read_text(encoding="utf-8"))

    status_schema = read_json("schemas/CR-14.assurance.read.v1.schema.json")["$defs"]["result"]
    proof_state_schema = read_json("schemas/step_up_proof.entity.schema.json")["properties"]["state"]
    enrollment_base = {
        "request_id": "audit_rq",
        "result": {
            "reference_id": "enrollment_a",
            "state": "COMPLETED",
            "expires_at": "2026-11-28T20:00:00Z",
            "version": 2,
            "record_kind": "ENROLLMENT",
        },
        "correlation_id": "audit_corr",
    }

    checks = []
    for state in ("COMPLETED", "VERIFIED"):
        value = json.loads(json.dumps(enrollment_base))
        value["result"]["state"] = state
        errors = [e.message for e in Draft202012Validator(status_schema).iter_errors(value)]
        checks.append({
            "case": "enrollment status " + state,
            "schema": "schemas/CR-14.assurance.read.v1.schema.json#/$defs/result",
            "value": value,
            "valid": not errors,
            "errors": errors,
        })
    for state in ("INVALID", "EXPIRED", "REVOKED"):
        errors = [e.message for e in Draft202012Validator(proof_state_schema).iter_errors(state)]
        checks.append({
            "case": "proof state " + state,
            "schema": "schemas/step_up_proof.entity.schema.json#/properties/state",
            "value": state,
            "valid": not errors,
            "errors": errors,
        })

    operations = read_json("COMMAND_CATALOG.json")["operations"]
    operation_id = "CR-14.assurance.factor.enrollment.begin.v1"
    operation_index, operation = next((i, row) for i, row in enumerate(operations) if row["id"] == operation_id)
    with (root / "CAPABILITY_MATRIX.csv").open(encoding="utf-8", newline="") as stream:
        capability = next(row for row in csv.DictReader(stream) if row["operation_id"] == operation_id)
    with (root / "STATE_TRANSITIONS.csv").open(encoding="utf-8", newline="") as stream:
        transitions = [row for row in csv.DictReader(stream) if row["transition_id"] in ("ST-029", "ST-077", "ST-078")]

    expected = [False, True, False, True, True]
    reproduced = [check["valid"] for check in checks] == expected
    print(json.dumps({
        "subject": "3564b6bc4273e6098aec05bdac487e7b91ca189b",
        "scope": "DOCUMENT_SCHEMA_ONLY_NOT_PRODUCT_RUNTIME",
        "expected_counterexamples_reproduced": reproduced,
        "checks": checks,
        "source_transitions": transitions,
        "enrollment_admission_evidence": {
            "operation_id": operation_id,
            "json_pointer": "/operations/" + str(operation_index),
            "assurance": operation["assurance"],
            "allowed_state": operation["allowed_state"],
            "semantics": operation["semantics"],
            "capability_matrix_assurance": capability["assurance"],
            "capability_matrix_proof": capability["proof"],
            "boundary": "These exact fields require STEP_UP and name approved recovery as an alternative. Absence of a complete first-factor bootstrap mapping is a documentary review finding, not a property this script proves by keyword search.",
        },
    }, ensure_ascii=False, indent=2))
    raise SystemExit(0 if reproduced else 1)


if __name__ == "__main__":
    main()
