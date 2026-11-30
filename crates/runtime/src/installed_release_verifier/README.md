# DEV-05 installed verifier custody contract (S3)

Production entry point is only
`verify_installed_release(authorization_path, release_trust_path) -> Result<(), InstalledVerifierError>`.
The context is always `/etc/genezis/release-verifier/context.json`. There is no
parameter, environment override, test flag or production clock override for it.
Errors are fixed variants, with no filenames, contents, IDs or syscall text.
Success is unit, not a serializable authority bearer. S4 owns CLI integration.

## Requirements for Chief/S5 provisioning

A privileged provisioning administrator is explicitly trusted, including mount
namespace administration, current registry/revocation selection, root selection
and time provisioning. This code does not establish those facts itself.

- In the isolated Linux contour, `/`, `/etc`, `/etc/genezis` and
  `/etc/genezis/release-verifier` must be real directories owned by UID0 with no
  group/world write. Every additional registry parent must satisfy the same rule.
  No symlink is accepted in either chain. Root-owned ACL write grants cannot be
  hidden behind a group/world writable mode; those mode bits are rejected.
- `context.json` must be a regular UID0-owned file with **exact mode0600** (including
  absence of special bits), closed typed JSON per S2. No real secrets are needed.
- `registry_path` must be absolute, structurally normalized and outside the release
  root. The regular registry file must be UID0/exact0600 and attached through an
  **immutable read-only mount**: FD `fstatvfs` must report RDONLY before and after
  verification. Merely chmod0400 or chmod0600 on a writable mount does not qualify.
  Provision the mount and bytes independently of the candidate. Registry content
  is parsed by the existing closed trusted registry parser; exact raw SHA256 and
  mathematically equal current version must match the independently supplied
  context pins. The same key remains subject to all existing signature scopes,
  revocations, validity and signed minimum-version checks.
- The CLI trust argument must equal `registry_path` byte-for-byte, without Path
  normalization. A different spelling/alias is not accepted. Both context and
  registry objects must be separate from candidate objects, not merely different
  lexical names. Custody chain identities are checked against the root. A pinned
  single accepted DEV-04 traversal receives independently pinned context/registry
  inode/dev identities through a crate-private seam. Every pinned object, including
  root, is checked before reopening for data/enumeration. Hardlink aliases reject;
  bind aliases either match identities or fail NO_XDEV. There is no second tree walk.
- `release_root` is independently provisioned, absolute, no-symlink and opened from
  a held system-root descriptor. Its actual directory dev/ino must match context.
  The same held FD is passed to the accepted filesystem verifier; its root-relative
  pinning still applies. At the end, a metadata-only openat2 of the provisioned root
  pathname must match that held root FD's initial dev/ino/metadata. This final FD
  is never substituted as the verification root. Custody pins are rechecked too. `release.json` is only the literal file selected by that old snapshot
  verifier; no CLI manifest/root override or untrusted expected context is used.
- Context must supply fresh independently established normal UTC labels ending Z.
  Window policy: positive width at most300 POSIX/system-clock seconds; start
  inclusive, end exclusive. Leap labels in provisioning windows are rejected as
  ambiguous to SystemTime. Fractions are compared exactly, including subnanosecond
  digits, without truncation. The administrator must withhold/expire provisioning
  when UTC is uncertain (including leap/smear/clock synchronization uncertainty).
  The system clock alone never authorizes: it must lie in this fresh provisioned
  window both before and after verification. Backward wall time and wall/monotonic
  elapsed discrepancy >2s deny. Absence/stale/future/invalid window denies.
  Authorizations must also be signed for the actual current UTC interval: old
  fixtures with a fixed historical `now` are not a real positive CLI test.
- `AUTH_FILE` is untrusted: structurally normal absolute or relative path, no
  symlinks, regular file only, read through a pinned FD without a protocol byte cap. Reads are bounded by
  the pinned stat size, require exact length/EOF and unchanged metadata, and use
  fallible allocation.
  Neither its location nor contents choose trust, expected identity, time or root.
  After verification, the retained VerifiedRelease rechecks the verified authorization
  and selected key intervals against the final window-checked UTC timestamp. This
  uses S4’s crate-private recheck_at seam without reparsing authorization or registry
  or reading the candidate again; exact fraction/leap and escaped JSON semantics
  remain the accepted verifier’s responsibility.

The short provisioning window corroborates an administrator-established UTC
anchor; it is not an NTP/PTP implementation or a proof against a malicious
privileged administrator. The administrator also coordinates context/registry
rotation. Resource failures and unavailable openat2/procfs/readonly custody deny;
there is no fallback to candidate keys, mutable registry or wall clock alone.

## Implementation and limits

All selection is O_PATH|NOFOLLOW with openat2 BENEATH|NO_SYMLINKS|NO_MAGICLINKS;
root-tree scans additionally use NO_XDEV. Pinned regular/directory objects alone
are reopened via a verified kernel procfs descriptor and internal numeric FD.
FIFOs/devices are not opened for data. Custody uses before/after metadata and root
reselections. Atime is omitted because reads can update it. All reads are bounded by actual pinned object size;
there is no arbitrary byte cap for auth, context or registry.

The accepted filesystem snapshot remains non-atomic. Pinning, signatures and
metadata checks do not prove build provenance, absence of malicious privileged
writers or long-term immutability of candidate files. Root custody and immutable
publication remain the administrator's independent responsibility. No candidate
binary, SQL, permit, startup, deployment or provisioning action is executed here.

## Tests and real CLI gate

Component tests exercise exact metadata policy, denied user-writable custody,
symlinks, actual hardlink aliases, writable-mount rejection, retained-pin mutation,
actual-size bounds/special-file rejection, exact version and fractional-time comparisons.
Some positive metadata predicates use explicitly synthetic Stat fields; those are
unit policy checks, **not** evidence of a provisioned UID0/readonly environment.
No component test changes the production context path or returns full installed
success through a private alternate root/context/clock.

S5 must run the real CLI against the actual fixed custody path in an isolated
privileged environment. UID1000/unprivileged temporary files or an in-process
harness cannot substitute. If root provisioning/read-only mounts are unavailable,
report that concrete blocker. Final correction qualification waits for Chief’s exact X′.

## Single DEV-04 composition follow-up

The public DEV-04 read/verify functions delegate with an empty forbidden list. The
crate-private variants alone accept ObjectIdentity pins. No public override or
caller-supplied installed trust identity is added. One traversal does selection,
classification, forbidden-object refusal, data reads and all original mutation
checks. Installed custody has no names/no_alias/RawDir loop. The old component
CHECKS.json remains pinned history; COMPOSITION_FOLLOWUP.json describes this source.

Alias refusal uses the existing InvalidPath diagnostic (and fixed InvalidFilesystem
in the filesystem composition). The public exhaustive FilesystemError enum and
public DEV-04 signatures remain unchanged; all extra seams are crate-private.

## DEV-05-CORRECTION-R1

The historical test name
`authorization_size_bound_is_explicit_without_echo_or_special_file_data_open`
is retained for existing runners. Its old 65537-byte rejection is replaced with
successful exact reads at 65536, 65537 and 131072 bytes of signed JSON plus harmless
whitespace, and actual pinned-size mutation, directory, FIFO and device refusals.
`strings_escaped_in_valid_signed_authorization_preserve_final_time_check` now
uses full snapshot verification and retained authority recheck, including large
valid documents, exact expiry refusal and large invalid signatures. The obsolete
partial-JSON `accepted_authorization_is_rechecked_after_io` is removed with its
duplicate parser. Historical CHECKS.json and COMPOSITION_FOLLOWUP.json remain history.
