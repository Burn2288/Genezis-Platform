# Exact C2 bounded discovery handoff

Frozen Source C2: `184a89c53557f676407c2e6328dbc9571a63876e`.
Tree: `8cb53d605cdf86bb27a6b9c06df9c9fef33e9981`.
Clean detached worktree `/workspace/s5-dev09-c2` remained exact and unchanged
before/after discovery and after the actual proposal. This carrier starts at
exact C2 and adds only `docs/development/DEV-09/stream-5/evidence/c2-discovery-01/`.
It must not be integrated into frozen Source C2.

Actual unchanged C2 dev09_discover.py ran four fresh cargo1.85 profiles with
--locked --no-run, then libtest --list --format terse and --ignored. Default
348 listed/9 ignored; feature365/11; module237/4; native1/1. These are inventory
counts only. No ordinary/module/native test bodies, no57/43/legacy rerun, no CI.

BEFORE/AFTER/AFTER_PROPOSAL.json record actual SHA/tree/clean status. COMMAND.json
records outer argv/exit/duration; discovery contains actual raw cargo/list stdout
and stderr, build argv/exits, inventories and binary SHA256 values. External
execve.txt independently records successful cargo and test executable argv.
VERIFICATION.json matches every expected build and all84 listing commands to
actual traced executions. Every observed test executable ran ONLY --list with
optional --ignored. Compiler/build-script/toolchain probes are compilation.

The actual exact-C2 dev09_binding.propose produced control_proposal.json, status
only PROPOSED_NOT_FROZEN, SHA256 `9d69f955da7169ee85d00fd2142f9d767309b576b3ecac8687b665d9b11ce242`.
Its inventories and old/new pins derive from C2; SUMMARY.json gives counts.
PROPOSAL_COMMAND.json records actual source/tree/argv/exit/proposal hash.
No external ControlC2 was created/frozen and qualification was not authorized.
Chief owns the later ControlC2 and CI. The first C1 inner cause remains UNKNOWN.
Earlier 43/57 results retain their original source subjects.

External orchestration/verification helpers are retained as evidence, never
installed into Source. HASHES.json enumerates every other file in this finite
prefix; its own bytes are bound by the carrier Git tree, avoiding self-hashes.
Privacy Guard inspected every retained byte before publication. Source C2,
main/D2/DEV08/C1 refs and all pre-existing entries are preserved. No new AI
sessions/subagents/delegation. achieved_level=NONE; production_ready=false.
S5 bounded discovery assignment complete; IDLE after publication. This is
engineering metadata evidence, not qualification PASS or independent audit.
