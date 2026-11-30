# DEV-04 Linux release snapshot adapter

`read_snapshot` accepts a caller-held standard `BorrowedFd` root and explicit
migration declarations. It returns private owned immutable bytes, exposed only as
borrowed `SnapshotEntry` values. It does not grant trust or signature approval.
No root pathname, authorization, registry, clock, secret, SQL execution, startup
or CLI command is acquired here. S4 composes it with the accepted verifier.

## Kernel and trust prerequisites

Linux `openat2` and a genuine usable `/proc/self/fd` are mandatory. Each release
selection starts at the supplied root using O_PATH|O_NOFOLLOW|O_CLOEXEC and
BENEATH|NO_SYMLINKS|NO_MAGICLINKS|NO_XDEV. Unsupported policy, missing/inaccessible
procfs, cross-mount resolution or a syscall failure denies; there is no weakened
fallback. Root must be an already-open directory. Its provenance, permitted owner,
permissions, mount namespace and custody are the caller's independently established
boundary; an FD is not proof of release origin. Root pathname renaming does not
change the authority of that held root object.

The root and all visited objects remain pinned by OwnedFd until final checks.
Names come from getdents through rustix fs-only RawDir over a held readable
Directory FD, with a growing buffer and no directory-entry-type trust. Invalid
UTF8 is rejected without lossy conversion. The implementation is iterative,
rejects empty/dot/dotdot/backslash/control components and duplicate enumeration.
Directories are traversed but not emitted as flattened payload entries.

Only after fstat classifies a pinned object as regular or directory may it be
reopened for data/enumeration. The only followed procfs path is a numeric FD under
the held fixed kernel `/proc/self/fd` directory, verified with fstatfs procfs magic.
The original FD stays live. The opened object's device/inode/type and stable
metadata must match the pin. Symlinks, FIFOs, sockets and devices are never opened
for data. A terminal symlink can be pinned under the O_PATH|O_NOFOLLOW Linux rule,
but its type is rejected, never followed. No arbitrary proc path is caller input.

With rustix default-features=false/features=[fs], its FD types are no_std polyfills.
One documented private unsafe borrow bridges the standard root FD for the bounded
synchronous call: ownership is never transferred, root never closed, no FD is
stored in the returned snapshot. No extra rustix API features are enabled.

## Read and mutation checks

Files are read to EOF with a 64KiB chunk buffer, not a 64KiB file limit. Allocation
failure fails closed; no arbitrary file-byte cap is introduced. Length is compared
to selected st_size. Identity, mode/link count/owner/device/size/mtime/ctime and
nanoseconds are checked before/after reads and enumeration; atime is intentionally
excluded because observation can update it. Every held object is reselected from
the root and compared after reading and again before return. Directory metadata
is checked too. Kernel failures return fixed FilesystemError variants without
paths, bytes or raw syscall messages.

These checks are **not an atomic multi-file snapshot** and do not exclude every
possible adversarial concurrent schedule or privileged metadata manipulation.
Trusted publication/custody must prevent hostile writers or provide an immutable
snapshot when that guarantee is required. Final in-memory bytes remain stable
after return; the adapter does not attest that the on-disk tree remains unchanged.

Declarations must be unique normalized direct numbered migration paths and match
present regular files. Missing declarations produce None, explicit false remains
Some(false); the existing integrity policy then rejects missing/nontransactional
numbered SQL. An unused/invalid declaration fails here. Declarations do not prove
actual SQL semantics or establish authority. No numbered range is expanded.

## Test-only faults

Private cfg(test) callbacks cause real file replacement, content-size change,
parent replacement and final-root metadata change at deterministic stages. A
private cfg(test) alternate read FD produces a real kernel EISDIR read error.
Neither callback state nor alternate FD exists in production; the sole public
entry point always constructs the normal context. Tests also exercise real
openat2/procfs, FIFO/socket metadata, /dev/null O_PATH metadata (without device data
IO), symlinks/loops/magiclinks, submount refusal, UTF8 and declarations. Container
bind mounts can cause NO_XDEV to deny /dev/null when selected from /dev; the device
classification probe therefore pins that fixed metadata-only fixture directly.

## DEV-04-CORRECTION-R1: discovered directory layout

The adapter's common path gate also rejects exact case-sensitive components
`.env`, `node_modules`, `fixtures`, `credentials`, before selecting/enqueuing any
file or directory. This preserves the accepted DEV-03/R1 policy even for empty
directories and nested empty trees, which are deliberately absent from the flat
snapshot. Existing fixed diagnostics are reused: InvalidPath here, and the
unchanged combined wrapper returns InvalidFilesystem. No names or bytes are echoed.

Only the four literal names are matched; no substring/glob, case folding, Unicode
normalization or content inference is added. Legal empty directories remain
traversed but not emitted. Similar names such as `.env.example`,
`node_modules-guide.js`, `fixtures-guide.txt`, `credentials-policy.md` remain legal.
Component tests explicitly compare this predicate with the unchanged integrity
policy on root/nested/descendant paths. Owned bytes and mutation checks are retained.
