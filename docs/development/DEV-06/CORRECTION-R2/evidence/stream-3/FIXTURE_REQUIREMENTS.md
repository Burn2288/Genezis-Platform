# S3 → Chief/S5: production A2-02 fixture and syscall contract

S3 owns only `crates/runtime/tests/dev06_r2_secret_port.rs` and this stream's
evidence. S5 owns fixture preparation, strace/CI and its shared runtime testfile.
No cfg(test) Synthetic release/secret/authority ports occur in the new test.

## Inputs and custody

Use the accepted isolated installed-startup preparation, not a harness replacement
for the installed verifier. The test reads `/inputs/config.json` as a valid base,
`/inputs/authorization.json` as signed synthetic authorization and the fixed
`/etc/genezis/release-trust/registry.json`. Protected context is the production
fixed context path. Config deployment identity must exactly match independently
provisioned context and authorization under the new S1/S4 binding. No identities
or secret values are printed by this test.

Keep the actual authorization, selected key and context UTC window valid for the
whole run, including61 real monotonic seconds of TTL wait and repeated snapshot
reads. Suggested window: independently provisioned fresh300s; grant no time/UID
or context override. Use the same read-authority contour as the accepted installed
startup qualification. Secret files, independently of executor privileges, must
actually be UID10001 exact0600. Protected context/registry custody stays unchanged.

Independently mount these two complete roots read-only:

- `/run/genezis-r2/secrets-a`
- `/run/genezis-r2/secrets-b`

All ancestry must satisfy the production open checks. Within either root keep
nested directories on the same filesystem (NO_XDEV), UID0/10001 and no group/world
write; use UID10001/0700 directories and UID10001/0600 real regular files.

The test preserves base deployment/process mode and other settings, sets config
version1 and substitutes only secrets_root/database/recovery refs. Supply every
other dependency in the base config in BOTH roots. Additionally supply in BOTH:

- `R2_ordinary/1` and `R2_ordinary/2`, distinct nonempty synthetic UTF8 values;
- `profiles/R2_recovery/1` and `profiles/R2_recovery/2`, distinct synthetic values.

Do NOT supply `R2_absent_required/1` in B. This absent ordinary dependency is the
additional failure condition in T04. Both recovery fields use the nested recovery
reference. Version2 changes only database or recovery refs, respectively.
Never echo fixture values during setup/build; retain the privacy guard.
Do not modify/rotate either readonly tree during this new test.

## Entry / inventory

Build the real runtime integration test with Rust1.85 and the integrated source
lockfile. New inventory is exactly one Linux ignored entry:

`dev06_r2_a2_02_t01_t08_real_mounted_secret_port`

Invoke its binary with:

```
--ignored --exact dev06_r2_a2_02_t01_t08_real_mounted_secret_port --nocapture --test-threads=1
```

This is additional to the existing isolated tests. S5 calculates denominators
from actual integrated inventory. S3 does not edit the existing S5 testfile.

## Mandatory syscall validation (S5-owned)

Every marker is `R2_SECRET_PORT_PHASE=ID unix_ns=N`; timestamps are observation
metadata only, never production authority. Collect stderr separately and use
strace epoch timestamps (`-ttt`) with FD path annotations (`-yy`). Trace only file
selection/metadata syscalls needed for the checks, e.g. open/openat/openat2/fstat/
newfstatat/fstatfs/statfs. Do NOT capture read/write buffers or fixture contents.

Independent production preflight first proves B is physically valid and then
that B's additional missing-key reference actually fails. Root B access is
EXPECTED during `PREFLIGHT_B_VALID` and `PREFLIGHT_B_MISSING`; statvfs also checks
both mount flags during preflight. Exclude these from the later prohibition.

| Phase span | Mandatory observable result |
|---|---|
| T02_B_VALID_BEGIN→T02_B_VALID_END | no B root selection/open, no FD rooted in B; test receives RestartRequired |
| T04_B_MISSING_BEGIN→T04_B_MISSING_END | same zero-B-open result, despite additional missing dependency |
| T06_CACHE_HIT_BEGIN→T06_CACHE_HIT_END | no A secret data reopen for cached version1 entries |
| T06_CACHE_EXPIRED_BEGIN→T06_CACHE_EXPIRED_END | A version1 secret data reopens after original60s TTL; cache hit must not extend expiry |
| T06_ORDINARY_VERSION_2→T07_RECOVERY_VERSION_2 | ordinary version2 selected; immutable version1 entry not overwritten |
| T07_RECOVERY_VERSION_2→T07_VERSION_1_CACHE_ISOLATION | nested recovery version2 selected |
| T07_VERSION_1_CACHE_ISOLATION→T07_E3_REVOKE_RELOAD_BOTH_TYPES | version1 entries reused separately; no version2 alias as version1 |
| T07_E3_REVOKE_RELOAD_BOTH_TYPES→T08_NO_PUBLICATION | revoke evicts; both ordinary/recovery version1 entries reopened under currentE3 |

Release verification legitimately reopens its own independently pinned release
files during each prepare call. Restrict cache/root predicates to the A/B secret
namespaces. A B-root selection may be a relative `run/genezis-r2/secrets-b`
openat2 against `/`, not only a literal absolute-path open. FD annotations and
root-prefix selection must both be considered. Syscall qualification is required:
test exit0 alone does not demonstrate before-open or TTL/cache observations.

## Error seam agreed with published S4

Published S4 `19c2351f92e4e1a02e34b62d46cad88e860f6af7` uses
`require_same_root` returning `SnapshotError::RestartRequired`; new test expects
that exact safe code for T02/T04. Revoke errors and a missing required file at an
otherwise unchanged B root remain `SecretUnavailable`. S3 changes no production
resolver/lifecycle code. Chief integrates S1/S4; actual new isolated execution is
pending S5's exact integrated subject, not claimed by local compilation.
