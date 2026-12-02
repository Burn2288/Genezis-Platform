# S1 cross review — release chain and CLI

Date: 2026-12-01 Europe/Kiev. Subject M `4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d` / tree `6e463651be01d19db030affff3b3eef8b977489a`. Product X6 `ec2534650b3b61b9c6fa7c281153ac7987bee980` / tree `c7b66b4970b93c7e907778cf18e05d4d1dd427c1`.

**CROSS_REVIEW_COMPLETE_NO_NEW_BLOCKER_IDENTIFIED_NOT_AUDIT2_PASS.** This is an additional source-derived engineering review, not another AI session, execution of the full suite, or an independent auditor verdict. No new counterexample or mandatory code correction was identified in the reviewed scope. This does not certify absence of all defects.

## Subject and authorship boundary

Read the full production source of `release_authorization/{mod,time}.rs`, `release_integrity/mod.rs`, `release_verification/mod.rs` and `apps/core/src/main.rs`. Followed their actual dependent contract/composition boundaries through `release_manifest/{mod,json}.rs`, `installed_release_context.rs`, `release_filesystem_verification/mod.rs` and `installed_release_verifier/{mod,time}.rs`. Compared with frozen RELEASE_TRUST, BUILD_RUN_CONFIG and authorization/manifest/issuer schemas. Sixteen inputs, exact byte hashes and M/X6 equality are recorded in CROSS_REVIEW_RELEASE.json. Existing tests are referenced as coverage, not claimed executed anew. The filesystem traversal implementation itself and a fresh execution of custody environments are outside this additional review; its boundary and glue were traced, not re-audited wholesale.

These reviewed release and CLI components were assigned to other streams. S1 authored loader accessors/CLI-mode assertion, dependency/lock/toolchain maintenance, module exports and closure Git evidence. Those own inputs are excluded from any claim of independent coverage here. Shared project participation and this existing reviewer identity remain disclosed. This report does not satisfy audit2 by itself.

## Crypto, strict representation and selected context

Authorization parsing first requires a JSON object; closed derived structs retain serde required/decoded-duplicate handling before conversion to a JSON Value. All numeric signed fields are raw canonical digit tokens, bounded to the interoperable 2^53−1 range; quoted, fractional/exponent and overflow representations fail before JCS conversion. Signature covers the complete canonical document excluding only `signature`, including non-context metadata such as authorization_id. The decoder enforces exact base64url spelling and 32-byte public keys / 64-byte signatures. Registry keys are parsed, weak keys refused and Ed25519 `verify_strict` is used. This is inspection of library use, not a cryptographic reimplementation/audit of dalek or JCS dependencies.

Registry and expected facts are separate required inputs. Registry revision uses exact PositiveInteger and must meet the signed minimum. Issuer/key IDs are individually unique in the accepted registry policy, lookup uses their exact pair. Current revocation and key validity precede signature success. Required scopes are ReleaseSigner and SHA256 over exact UTF-8 selected deployment/channel, not attacker-supplied scope strings. Every selected identifier, source commit/tree, manifest/plan/phase0 digest and migration endpoints is compared without normalization.

The combined verifier first validates the selected immutable snapshot and checks independently selected release ID/source commit/tree. It constructs ExpectedRelease with computed digests and checked migration target. It does not derive trust/selection from the authorization. Success types have private construction and no deserialization/bearer path.

## UTC, lifetime and final admission

Authorization time is explicitly supplied; uncertain/invalid time fails closed. Valid UTC labels use the finite known positive-leap table; arbitrary :60 labels fail. The internal elapsed-second scale includes inserted leap seconds. Fractions remain exact decimal strings with trailing zero normalization, preserving half-open comparisons even beyond nanoseconds. Authorization satisfies issued<=now<expires, positive lifetime and <=604800 elapsed seconds; key intervals are likewise half-open.

Installed admission uses the actual system clock constrained by a separately provisioned short context window and wall/monotonic agreement. It retains the authorization proof of the selected key, then, after filesystem/custody/path checks, rechecks **both** authorization and that key's validity at final time. No second candidate traversal, caller-selected key or untrusted authorization re-read supplies that final evidence. Subsequent external revocation is not magically discovered: current pinned registry custody/provisioning remains a declared prerequisite. Finite leap history is an explicit future-maintenance boundary, not a claim about unknown insertions.

Coverage references include `signed_numbers_are_canonical_and_interoperable_not_rounded`, `strict_crypto_and_canonical_base64url_and_redacted_failures`, `every_expected_field_is_compared_without_normalization`, `invalid_leap_seconds_fail_in_all_five_time_inputs`, `verified_intervals_recheck_exact_key_expiry_and_not_before`, and `verified_release_rechecks_selected_key_not_just_authorization_expiry`. These references do not substitute for the separately organized CI execution.

## Manifest, payload and migrations

Manifest parsing requires exact closed root/file objects, rejects decoded duplicate keys and structurally excessive nesting before recursive construction. Integers are checked mathematically before binary64 canonicalization and compared both with the actual represented integer and canonical decimal spelling. This avoids silently signing rounded file sizes/schema values. The complete canonical root is retained, including schema fields not exposed as public getters. Schema min/max order and target containment, fixed target/toolchain/version fields and RFC3339 metadata dates are checked.

Integrity checks paths before maps, so duplicates cannot disappear; it rejects empty/dot/dotdot/backslash/control/absolute forms, prefix collisions and non-file entries. Reserved literal components are rejected in both snapshot and manifest. Required layout, every listed size/hash and absence of unlisted payload are checked. Detached vendor-lock is independently hash-bound; phase0 is bound both as payload and independent checksum. Asset digest uses actual web/assets bytes, UTF-8 byte sorting, stripped literal web/ prefix and NUL + lowercase hash + LF encoding.

Migration sequences are parsed numerically and globally unique, including aliases with leading zeroes; they must be positive and no greater than target. Every numbered migration requires explicit transactional=true. Initial schema0, no-op empty pending plan and retained history are supported. Pending entries must be exactly contiguous from from_schema+1 through target, with no downgrade and target<=2^53−1. It iterates actual entries, never an attacker-sized integer range. The canonical signed plan binds ordered sequence/path/checksum/transactional values derived from checked bytes.

`canonical_plan` is a public serialization/shape helper, not a standalone file verifier or authority constructor. Normalized filenames, actual size/digest checks and filename-to-sequence consistency are supplied by verify_integrity before that helper is used for admission. Likewise declared transactional policy is not proof that arbitrary SQL is semantically transactional. Manifest backend/frontend lock hashes remain signed metadata; this scope does not prove build provenance, ELF identity or content classification for arbitrary credentials/dumps.

Coverage references: `root_and_file_decoded_duplicate_keys_are_rejected`, `manifest_coverage_layout_and_payload_are_exact`, `independently_bound_vendor_phase0_and_assets_fail_when_rehashed_payloads_pass`, `migration_contiguity_numeric_order_history_and_empty_plan`, `migration_sequence_aliases_invalid_names_and_transaction_flag_are_rejected`, `missing_large_untrusted_range_does_not_expand_work`, `asset_encoding_uses_utf8_not_jcs_utf16_order_and_terminal_newlines` and reserved-path correction tests.

## Installed context and CLI reuse

Context parsing is object-only at root and nested migration levels, retaining decoded duplicate and unknown/missing rejection. Exact unbounded registry revision is separate from u64 device/inode and bounded from_schema. The fixed context path has no production override. Installed glue selects root once, checks independently provisioned dev/ino, external registry custody/0600/read-only mount/digest/exact revision and literal trust-path equality; it rejects protected metadata identity inside the release via the existing forbidden-object seam. AUTH_FILE is untrusted but read only after normalized safe selection as a pinned regular object with actual-size checks, allocation/IO failures and no arbitrary 64KiB protocol cap.

CLI accepts only the exact artifact verify command and three unique flag/value pairs, order-independent. Manifest must be literal release.json; authorization/trust paths are checked without echoing arbitrary arguments. Invalid usage returns64; syntactically valid but refused verification returns78; only successful installed verification emits RELEASE_VALID and0. Help/version do not trigger verifier/startup. Non-Linux verification fails closed. No alternate trust injection, candidate binary execution, serve fallback or environment config override appears in this command.

Library errors carry fixed categories; CLI outputs are fixed strings. This is source-level diagnostic review, not a universal proof against resource exhaustion, transformed-data disclosure or privileged provisioning compromise. UID0 provisioning administrator remains trusted by contract.

## Findings, probes and delivery

No new blocking discrepancy was identified against the assigned frozen contracts. No new untested corner case was identified that warranted a probe; no full CI was rerun and no stale test result is presented as new execution. Earlier CHAIN-N1 concerns test orchestration timing, not these release mechanisms, and remains separately recorded.

Only this Markdown report and CROSS_REVIEW_RELEASE.json are added to the existing stream1 report branch. Product M/X6, frozen D2 and main are unchanged. Report commit/tree are supplied outside the files, avoiding recursive self-SHA. Chief auditor determines acceptance using this coverage plus actual CI evidence and the other review streams. No audit2 PASS or merge authority is assigned here.
