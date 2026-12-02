# DEV05 S5 real installed CLI qualification

Preparation base: `40edefad9af396fe3069ccf20a531149f1bbb1f1`, tree
`9e329b69d7c1ddffd0ae328e0fb0e7633a3ba2bc`. S5 edits only new fixtures/evidence
here. S1–S4 own production code. No extra AI sessions, reviewers or auditor launch.

## Custody and privilege

Direct unshare is unavailable (`/proc/self/uid_map` read-only). Docker is available
and supplies an independent mount/user boundary, without changing host `/etc`.
UID0 provisioning creates separate named volumes for release, fixed context,
external registry, trusted installed binary and untrusted authorization. Volumes
are then mounted read-only in a fresh verifier container. Registry ownership0,
exact0600, regular type and FD `fstatvfs(ST_RDONLY)` are checked in preparation;
fixed context is0600/root and all custody-directory components are root-owned,
not writable by group/other and not symlinks. Actual root dev/ino are provisioned
from the mounted release, not supplied by the signed authorization.

Chief `DEV-05/DECISIONS.md` published at `5139f9d6c60c911d25b7084e3338e1dbd6ced02e`
resolves privilege: an authorized operator runs the verifier, with no setuid or
relaxed file modes. The host launcher is UID1000; provisioning/operator inside
the isolated container is UID0. A genuine UID10001 CLI case must fail78. This
does not claim successful nonroot access to root0600 files. The earlier question
about setuid is resolved by that published decision; no production override is added.

Container privilege is dropped after provisioning, network namespace has
`--network none`, root filesystem and custody mounts are read-only, and the
trusted binary executes only by absolute installed path. No candidate-provided
binary, key, context provider, environment flag or helper enters production code.
Root provisioning administrator and host clock remain explicitly trusted.

`custody_suite.py --capability-only` is preparation only. It reads custody and
traces harmless `/usr/bin/true`; JSON explicitly says `verifier_executed:false`.
It is never counted as an artifact-verify positive. Full mode calls the actual
freshly built installed `genezis-core artifact verify ...`.

## Material, clock and scenarios

`fixtures/generate.py` uses its own public deterministic synthetic Ed25519 seed,
Python cryptography and RFC8785. It independently computes/signs manifests/plans
and verifies signatures before serialization. No real keys are used. Generated
material/provenance bytes are hashed and published as inputs to the actual run.
Initial, upgrade, no-op, ordinary empty directories, near names, case-distinct and
Unicode-distinct names are positives. The payload binary is an executable canary
script, and SQL is unmistakably synthetic; neither may execute.

Full runner obtains a recorded real UTC from the isolated environment before
signing. Authorization is valid from now−1min through now+1h. The authorized
provisioner independently refreshes context UTC for each case, with a30s expiry,
without deriving time from authorization. Future and expired documents are
genuinely signed. Replaying the fixed example material at a later time is not a
positive clock test: final/Actions runners regenerate it with a recorded UTC.

89 cases in `fixtures/cli_cases.json` cover every numbered class from Chief's
ENGINEER_PROMPT §7. The case IDs identify the class; class18 instrumentation also
applies to every case:

1. Missing/invalid custody context, owner/mode/parent custody, nonroot admission.
2. Root identity/path substitution.
3. release.json substitution.
4. Registry placed in candidate release.
5. Rogue signed document and self-selected registry argument.
6. Registry owner, exact mode, type and writable mount.
7. Symlinks, changed pin, untrusted AUTH safety/size and parent custody.
8. Old registry, mismatched current version, revocation and expired key.
9. Genuinely signed expired/future authorization.
10. Missing, stale and future authoritative UTC.
11. Wrong independently selected deployment/channel.
12. Wrong selected release_id/source_commit/tree.
13. Changed binary, vendor, asset, phase0 and vendor lock bytes.
14. Missing/false migration declarations and wrong from-schema.
15. Recomputed candidate manifest hashes without renewed valid authorization.
16. Four forbidden components at root/nested/deep empty-tree positions.
17. Missing/duplicate/unknown/invalid arguments and unsupported commands.
18. Actual syscall observation and executable canary non-execution.

Each CLI invocation is traced with strace process/network/file events. Exactly one
execve of the installed binary is required, no execveat, no further exec and no
network syscalls. Candidate canary marker must remain absent. Raw traces and both
CLI streams are published, together with provisioned custody entries, mounts,
argv, actual/expected exit and hashes. These are bounded observations of each
tracee, not a claim that strace proves every possible internal computation.

## Exact final execution and later Actions replay

No final qualification before Chief publishes exact X5. This runner and all
fixtures/requirements/allowlists must already be included in that source SHA.
The runner rejects a different checker/source, requires explicit authorization,
uses a fresh source/target through the unchanged DEV04-R1 runner, and preserves
all166 old names,66/35/151/12/86/106 and49 addressed directory scenarios. The old
unsupported no-arguments `artifact verify`64 remains required. Help/version0 and
all new real CLI exits0/64/78 are tested.

Prerequisites: Linux x86-64, Docker daemon able to create isolated UID0 containers
and read-only volumes, working procfs/openat2, Python3, Rust/Cargo1.85.0, openssl,
and Python3.12 (not Ubuntu22.04 default3.10) with the exact signing packages in `fixtures/requirements.txt`. Docker build uses
a pinned Debian digest and pinned python3/strace packages. Network is permitted
for dependency/tool-image setup, never for the verifier tracee. Actual tool image
ID, Dockerfile digest label and package provenance are retained.

```text
python3.12 -m venv --copies /tmp/dev05-signing
/tmp/dev05-signing/bin/pip install -r docs/development/DEV-05/fixtures/requirements.txt
PYTHONDONTWRITEBYTECODE=1 python3 docs/development/DEV-05/evidence/run_checks.py --repo REPO --source-sha X5 --source-tree TREE --checker-sha X5 --output NEW_SCRATCH --cargo-home CARGO_HOME --rustup-home RUSTUP_HOME --signing-python /tmp/dev05-signing/bin/python --qualification-authorized
```

The signing interpreter must be Python3.12 with a physical copied executable.
The runner resolves its path; a symlinked venv can bypass its installed packages.
Do not replace package pins to accommodate Python3.10.

Actions can run those same commands on an authorized Ubuntu Linux runner with
Docker. No workflow/auditor is automatically started by this package. If the
protected environment cannot be created, preserve raw failure and report PARTIAL;
do not switch to an in-memory harness or weaken custody to obtain exit0.

`artifact_paths.json` lists871 final report/input/raw-log paths. Tool/source/target
scratch trees are not publication artifacts. Publication separately copies only
that allowlist after validating outputs and unchanged inputs. Source SHA differs
from delivery SHA; RESULT never embeds its own delivery SHA. Baseline and historic
evidence stay untouched; frozen D2 and main remain unchanged. Independent PASS,
achieved level and DEV06 are outside S5 authority.
