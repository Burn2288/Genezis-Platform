# DEV-06 S3: typed mounted-secret resolver

Normative inputs: frozen BUILD_RUN_CONFIG §4 and deployment-config schema's
`file:///[A-Za-z0-9_-]{1,128}?version=[1-9][0-9]*` references. Existing accepted
config parse/validate and its distinct recovery-reference shape are preserved:
SecretRef remains strictly single-key; separate RecoveryRef admits nested keys
only under the recovery_profile_ref/recovery_policy_ref schema. Neither type
decodes URLs or normalizes unsafe components.

## S1/S2 integration seam

S1 adds `pub mod secret_resolver;` to runtime/lib.rs. Existing runtime Cargo inputs
already provide genezis-contracts and Linux-only rustix fs; no dependency change.
S3 edits only this directory. No installed verifier changes.

All platforms:

- `SecretRef::parse(&str) -> Result<SecretRef, SecretError>`; exact raw ASCII grammar,
  version `&PositiveInteger` from `version()`, no u64/float conversion or URI cap.
  The original canonical decimal version is retained privately for the filename.
- `RecoveryRef::parse(&str) -> Result<RecoveryRef, SecretError>`; raw ASCII
  alphanumeric/underscore/hyphen path components, no empty/dot/dotdot segments;
  version1..16 positive decimal digits and total reference length<=256 bytes.
  `version() -> &PositiveInteger`; redacted Debug, no Serialize/Display. The S2
  dependency enum can retain distinct Secret and Recovery variants.
- `SecretValue::expose<R>(&self, impl FnOnce(&str) -> R) -> R` is the explicit
  consumer boundary. No Serialize, Display, Deref, AsRef or public value constructor.
  Debug of ref/value/resolver is redacted. Errors are fixed codes with no input.

Linux only:

- `SecretResolver::open(path: &std::path::Path, authority_epoch: PositiveInteger)
  -> Result<Self, SecretError>` is the production configured-path route. It rejects
  relative, non-UTF8, control/backslash, duplicate/trailing separators and dot/dotdot
  components without normalization. From held `/`, it pins and rechecks every
  directory prefix with NO_SYMLINKS/NO_MAGICLINKS and immutable directory policy.
  Deliberately mounted roots are allowed along this trusted config ancestry.
  After root selection all reference traversal uses NO_XDEV. S4 should call this
  method with the validated config path or provide equivalent FD provenance.
- `SecretResolver::new(root: std::os::fd::BorrowedFd<'_>, authority_epoch: PositiveInteger)`
  pins an independent configured absolute secrets_root directory FD. The caller
  selects/opens that root from trusted configuration with safe ancestry; a secret
  reference cannot select a root. Constructor duplicates the root through openat2.
- `resolve(&mut self, reference: &SecretRef, authority_epoch: &PositiveInteger)
  -> Result<SecretValue, SecretError>` requires equality with the current trusted
  epoch, before cache access. Callers must obtain epochs from their real trusted
  authority, never from config version, secret contents or a locally invented
  counter. A different scope/authority should have its own resolver instance.
- `resolve_recovery(&mut self, reference: &RecoveryRef, authority_epoch: &PositiveInteger)
  -> Result<SecretValue, SecretError>` shares the same cache/epoch/FD-read path.
  Cache keys retain the reference type, path and immutable version. Every nested
  directory is independently classified, pinned and reselected before success.
- `revoke(&mut self, expected_epoch: &PositiveInteger, next_epoch: PositiveInteger)
  -> Result<(), SecretError>` atomically clears the whole resolver cache and
  retires the old epoch. The new epoch must be externally supplied, different and
  never previously retired in this instance. This conservative resolver-wide
  invalidation covers all reference/version entries; stale epochs deny even on
  cache hits. On restart the caller must supply the authority's current epoch;
  this module does not invent a persistent authority store or authorize rotation.

Cache entries are keyed by exact typed key+version; monotonic TTL is strictly
less than 60 seconds measured from before IO. Expired entries are removed; failed
reads never cache success. No stale-value fallback. Returned values are ordinary
owned consumer values: revocation denies subsequent resolution; it cannot erase
copies a consumer already exposed. Consumers must not log, serialize or retain
secret text past their authorized operation. No promise of heap zeroization.

## Filesystem checks

Root/key must be directories owned by UID0 or UID10001 without group/world write.
Files must be real regular UID10001 exact mode0600 (including no special mode
bits). Selection is O_PATH|NOFOLLOW, openat2 BENEATH|NO_SYMLINKS|NO_MAGICLINKS|NO_XDEV
at root/key/version. FIFO/device/socket/directory/symlink never opens for data.
The already classified FD is reopened only through verified kernel procfs using
its internal numeric FD. Identity and full stable metadata are checked before
and after read, and key/version names are reselected against the held root.
Atime is intentionally excluded. All failures are closed; no alternate backend.

The 8192 limit applies to raw bytes before removing exactly one optional terminal
LF byte. CR, internal newlines and a second terminal LF are preserved; no trimming
or normalization. UTF-8 is mandatory. Empty bytes are allowed by this generic
resolver; the consuming protocol validates its own nonempty/value requirements.
Reads use try_reserve, exact stat length, one extra detection byte and EOF; growth,
short read, changed metadata and IO errors deny. Version filenames beyond the
host filesystem NAME_MAX remain valid references but fail resolution via the
normal filesystem error; there is no invented reference-version numeric cap.

## Validation and boundaries

Component harness imports these exact source files with baseline contracts and
rustix=1.0.8/fs, outside the repository so S1-owned lib/Cargo remain untouched.
Twelve synthetic component tests cover grammar, huge versions, redaction, byte/
UTF-8/LF policy, symlink/FIFO/device classification, custody policy, exact reads,
EIO, TTL boundaries and explicit revocation. Synthetic Stat/cache fixtures do not
claim successful UID10001 production custody. S5 must exercise actual isolated
UID10001/mode0600 files, mount escapes, end-to-end resolution/cache/revocation.
Full qualification waits for Chief's exact integrated X; no readiness/audit claim.

## Addressed follow-up

Full prompt read at `7ad61fbdcc21e038d4b484c5d5db95c684672697`. Recovery schema
bounds apply only to RecoveryRef; no ordinary SecretRef widening or version cap.
The original evidence directory is pinned to source147cb41 and remains historical;
followup-evidence records the updated source and twelve component tests separately.
Real positive mounted UID10001 resolution and full integrated qualification remain
S5's responsibility after Chief publishes exact X. All existing file/IO/UTF8/size,
TTL, epoch, fixed-error and redaction invariants apply to both reference types.
