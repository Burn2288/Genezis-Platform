# DEV08-INT-03 — portable old-regression command validation

Only qualification/dev08_collect.py changed among qualification/product inputs.
CLI resolves its local repo before validate and staging imports. Recorded producer
argv is checked independently of that local root: exactly nine nonempty strings,
fixed ordered flags, absolute canonical POSIX paths, no traversal/backslash/NUL,
and program exactly recorded --repo + DEV07 qualification/run.py. Missing,
duplicate or extra flags/arguments and a different program are rejected.
All source/pins/count/exit/raw semantic and exact37 tamper checks are unchanged.

Reproduce metadata-only evidence:
`PYTHONDONTWRITEBYTECODE=1 python docs/development/DEV-08/stream-5/INT03_METADATA_CHECK.py`
The script extracts and executes only the actual argv helper AST, with synthetic
metadata. Valid Linux argv is accepted while a different PureWindowsPath local
root is represented; this is a platform-independent metadata simulation, not an
actual Windows execution. Nine malformed variants are rejected. CLI resolve is
checked statically. INT03_METADATA_EVIDENCE.json contains actual output.
Collector AST parsing and git diff --check passed. No collector package validation,
product/native/full CI, freeze or Delivery ran. No transferred owner files changed.
Cancelled run metadata remains Chief-owned; S5 did not inspect or alter that run.
Chief must integrate this source, freeze fresh exact source/control and run the
one completed full locked CI. S5 stops after publication.

achieved_level=NONE; production_ready=false. No main/D2/deployment/DEV09 changes.
