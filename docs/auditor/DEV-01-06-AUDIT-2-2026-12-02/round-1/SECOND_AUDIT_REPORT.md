# Second independent audit findings on frozen M′

Author `GENEZIS_Platform_Independent_Auditor_2`, dedicated Codex audit-only session, 2026-12-02. Chief Engineer publication is pending. [Appointment](AUDIT_2_APPOINTMENT.md) · [Independence](AUDIT_2_INDEPENDENCE.md) · [Scope](AUDIT_2_SCOPE_MATRIX.md)

| Subject | Commit | Tree |
|---|---|---|
| Frozen M′ | 5652009cef9e0d66d74512387ded8331736a42de | 046137e134def3af7785b6a9f917f03c0bd7012a |
| Qualified X6′ | c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c | cf917526c19ab5d30511f0b0923b73cab6dfeb69 |
| Delivery D6′ | 9a4a228a68ade0fac5896c57de201175dd2f12d7 | 14c8a35cfc2a7f0b2abecbaa0696d1d1e1a84b06 |
| Main baseline | c40fefe4fd4641304b2aeb902df1263f8fd292a0 | ee49cf1f2ec4f3f7ee55418943aa5d10cc6beb61 |

Frozen D2 delivery `5d1c3262e936c5a2bb3f8cdb1743cee099103842` and the three active audit objects resolve the same `docs/d2/v2` subtree `edc8f929ceea476e7a3a269e6417b69d10247f5f`.

## A2-01 · Startup release approval loses its deployment binding

**Open, DEV-06 and composition.** RELEASE_TRUST §§ Trusted release approval and Finite documentary negatives require current approval for the selected deployment. BUILD_RUN_CONFIG §§3–4 put release verification ahead of secret resolution and identify deployment_id as a static configuration value. DEV-06 prompt §8 integrates that release check into preparation. The expected startup boundary rejects a release approved for a different deployment before resolving configured secrets.

The installed verifier constructs `ExpectedSnapshot.deployment_id` from protected context `c.deployment_id` and successfully verifies within that scope (installed_release_verifier/mod.rs lines 299, 371–397, 406–416). Its success is `()`. The lifecycle adapter accepts two paths and propagates only success (config_snapshot/lifecycle.rs lines 11–45). It loads a separate config and then sequences `release.verify()?` directly into `secrets.resolve_required(&config)?` (lines 217–239). The typed configuration contains its own deployment ID (effective_config.rs lines 481–483). No comparison is possible via the verifier's return value and no expected deployment travels into that call from the startup configuration. Consequently, with independent valid inputs for differing deployments the release check can complete and the secret stage is reached for the config deployment. This is an admission-preparation defect. Production publication, network, SQL and READY remain blocked by the explicit downstream ports.

Reproduction by static trace is captured in [FINDINGS.json](evidence/FINDINGS.json). The qualified startup results list valid, pilot, invalid_config, invalid_release and missing_secret. Those cover per-input rejection and order, with no row comparing two individually valid deployment identities. Correct the seam while preserving the verifier's independent context and retain a matched-deployment control and a mismatched-deployment rejection assertion before secret access. The DEV-05 standalone CLI need not accept a config input for this correction.

## A2-02 · Retired epoch tracking is discarded when a reused SecretPort changes roots

**Open, DEV-06 and composition.** BUILD_RUN_CONFIG §4 and DEV-06 I02 require explicit revocation to evict and deny old authority epochs. The exported lifecycle `SecretPort` stores a current epoch and delegates retirement checks to the retained resolver. On a different effective secrets_root, it replaces the resolver after open and before required references have all resolved (lifecycle.rs lines 91–148). The replacement resolver initializes `retired` empty (secret_resolver/linux.rs lines 223–247). Its revoke guard rejects only current or locally retired proposals (lines 251–267). A prior epoch rejected by the resolver at the first root is therefore no longer recognized as retired by the same port after replacement. Even failed preparation after successful root open retains the replacement. This is a scope and state propagation issue across the long-lived port, with no evidence of active snapshot replacement or live authority use.

The review is static. The existing I02 cases exercise epoch retirement within one resolver or the basic startup path. The correction should keep retired-epoch protection across resolver changes on a reused port or enforce an explicit port lifecycle boundary before accepting configuration for another root. Add a scoped comparison of a root change and a failed preparation against the same retirement control.

## Historical DEV06-AUD-F01

Corrected for its original scope. The X6→X6′ object comparison isolates `secret_resolver/linux/tests.rs`. The test establishes the initial mode on the pinned descriptor, verifies an unchanged descriptor compares equal, changes 0700 to 0750, verifies the same descriptor reports the change and compares unequal, then restores 0700. Production `same()` includes `st_mode` and its source is identical across the correction. The test condition no longer depends on a directory timestamp advancing after child creation. [Exact patch](evidence/HISTORICAL_F01.diff)

## Independently checked evidence

- Recomputed all 12 ledger normative blob/SHA-256 identities, all six historical source/delivery tree pairs and scope path differences, main ancestry and the R1-only test delta. The DEV-01–05 path lists match the historical ledger. DEV-06 adds the explicitly superseding R1 test change.
- Executed the preserved engineering integrity verifier against exact local Git objects. Confirmed 6,871 source entries and hashes, 1,435 preserved qualification outputs, 1,434 declared output hashes, 8,817 matrix rows and 22 D6′→M′ closure metadata deltas. The copied verifier output has a historical audit status field that belongs to the verifier itself.
- Independently compared 1,435 local expanded qualification artifact files to their Git-derived SHA-256 values and both full local integrity matrices to recomputed matrices. Parsed raw workspace stdout for 254 passing instances and consumed all 209 accepted names with multiplicity. Confirmed 35 unique requirement IDs. The reused integrity validator checked all A–N groups, the three isolated names and five startup executions, including recorded side-effect guards.
- Queried GitHub's artifact metadata for both runs. The returned IDs, control SHAs and archive digests match the handoff. The local comparison operates on expanded files, and the GitHub archive digests are provider metadata. No local recomputation of the compressed ZIP digests is claimed.

## Evidence reused and open review work

Qualified CI 46539878509/job 142275464716, exact integrity CI 46856371488/job 143373879036, S1/S2/S4 cross-reviews, S3 correction repeats and S5 qualification/integrity work keep their original provenance. The two failed historical runs remain part of the record. The inherited regression inventory reports 89 CLI, 9 audit probes, 31 extra controls, 66/35/151/12/86/106 regression groups and 49 DEV-04 R1 controls. The 257 discovered tests comprise 254 ordinary and three isolated names. A host test run by this session was unnecessary to establish the inspected source flow. No product qualification was rerun.

The source inspection and evidence binding above support the open dispositions. A complete individual semantic disposition for each historical changed file and each remaining DEV-01–05 normative clause is still pending. Final full-scope positive applicability is withheld. The native startup checks needed for correction acceptance are scoped to A2-01 and A2-02.
