# S1 Registry component delivery

DEV-09 [████████████░░░░░░░░] 60%, delta0pp (Chief PROGRESS); S1 [████████████░░░░░░░░] 60% ACTIVE; S2 60% ACTIVE; S3 70% ACTIVE; S4 60% ACTIVE; S5 20% ACTIVE. No self-awarded progress or independent audit verdict.

## Exact source and applicability

Registry source `98f014f4595fa6fb10d1b80bb19a9c10b287f8d7`, tree `dcce694df59aeb64ff403fb246fa19e62d21e6ee`, branch `dev/dev-09-stream-1`. Relative to H8 only owned registry.rs and stream-1 documents/evidence changed. Delivery adds evidence/docs only; no self-SHA embedded. Baseline H8 `3bc87d5bd23a82f466fd85f2f1be389467006e9e`. Chief instructions consumed from `23f3b3d9` branch snapshot; no Chief/peer files edited.

Actual peer composition uses Chief `6dac964266c9e36638cf0aef25cc3323096a350c` wiring/dispatcher, S3 `fd798e4e8d5322f41468dac7c1457929cdaa6ede` policy and S4 `12dac1cb32d6e1c7ccedba73be74de9eed7f3dc5` execution. Real files, no peer mocks/stubs. Local composition commits and every consumed crate/Cargo/vendor/config file blob+SHA256 recorded in evidence/composed-01/*.inputs.json. Final composition `aab0a53cc6db58518dbb698083451b3cc134ce23` tree `c49440c566a67e03e251312450e9979fc53c0fc3`. Only owned source/docs published; composition branch is local, reconstruct with recorded owner blobs. Later peer revisions are not implicitly qualified.

## Engineering checks

Raw stdout/stderr, actual exits and subjects: [CHECK_RECORD.json](evidence/composed-01/CHECK_RECORD.json). Feature cargo check exit0 at0306ca9c; actual command_dispatch module tests29/29 and default cargo check exit0 ate5e4ff03. Final Registry tests12/12 exit0 ataab0a53c. Final source adds only cfg(test) semantic-binding tests aftere5; default check is expressly bound toe5. Final rustfmt edition2024 check exit0. Prior unresolved add/add merge attempt exit101 preserved as unqualified attempt01, not attributed to final source. Hash inventory covers unmodified raw artifacts; build warnings retained.

Tests exercise unbounded/exact selectors, unknown versus unsupported/no fallback, whole-candidate duplicate rejection with unchanged live identity, reserved IDs/lanes/aliases, actual owner/key/kind/port/schema/reference mismatch, semantic sorted fingerprints, old snapshot identity/pinning, stale/failed activation and concurrent one-winner generation race. Extra tests prove stable handler identity changes hash without callback execution and matching ports cannot hide wrong policy tuple. The deliberately panicking test-only callback asserts Registry never executes handlers; it does not replace S4 implementation.

## S2/S5 observables and probes

Use actual RegistrySnapshot::fingerprint().as_hex(), generation().to_string(), len()/is_empty(); held SelectedCommand::generation()/fingerprint()/same_registration(). Internal RegistrySlot::snapshot()/activate(expected,next,candidate) expose controlled mechanics. Capture snapshot fingerprint/generation/count and held selection identity before/after duplicate candidate build or failed stale activation: all remain unchanged. Two valid competing activations at same expected generation yield exactly one success. Old Arc keeps old descriptor/schema; separate policy source must recheck current revocation. No public arbitrary registration/authority seam is opened for probes. S2 closed feature facade may compose finite scenarios using these crate-internal APIs; coordinate new signatures through Chief.

Production publication always AuthorityUnavailable. Only Normal dev09.fixture.* READ and exact DEV08 create/update protected version1 accepted. Descriptor exact canonical S3 fixture policy and actual compiled S4 contract are mandatory. No production authorization, durable registration audit/CAS claim, SQL/direct-send handler port or generic mutation adapter added.

## Remaining integration

Chief/S5: compose final source with current peer/facade revisions, run authorized exact-source full locked qualification, native PostgreSQL and inherited freeze checks, then assess progress. These checks are NOT_RUN by S1. Component implementation and targeted engineering evidence delivered; no overall READY/PASS, independent audit, main merge, deploy, DEV10 or production activation claim. S1 available for concrete integration fixes within registry ownership.
