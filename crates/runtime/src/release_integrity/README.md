# DEV-03 selected-snapshot integrity

`verify_integrity` accepts an immutable flattened in-memory snapshot. No OS adapter,
filesystem read, archive extraction, listener, SQL execution, startup or CLI command
is implemented. Entry kinds and immutable bytes are provided by the caller, not
inferred from paths. The synthetic provider does not attest OS metadata or SQL
semantics. The caller must preserve the selected bytes through authorization/use.

Order and policy:

1. Validate every snapshot path before constructing a map. Reject absolute/empty,
   empty components, dot/dotdot, backslash, Unicode control characters, duplicate
   paths and any file/descendant collision. Reject Symlink and Special entries.
2. Select exactly `release.json` and parse with the S2 closed typed parser. Manifest
   schema, complete canonicalization and schema_min/target/schema_max ordering are
   that parser's responsibility; no reconstructed subset is used for its digest.
   Apply the same path/uniqueness/collision rules to manifest files.
3. Require `bin/genezis-core`, `web/index.html`, at least one `web/assets/**`,
   `web/vendor/telegram-web-app.js`, `migrations/phase0.sql`, at least one
   `LICENSES/**`, `sbom.json`, and independent `vendor-lock.json`. Flattened fixtures
   contain no directory entries. Every snapshot payload except release.json and
   vendor-lock.json must occur exactly once in manifest.files; neither metadata
   file belongs in that list. Extra or missing payload denies.
4. Compare every actual payload byte length using ManifestInteger equality and
   SHA256 lowercase hex. Independently compare vendor-lock bytes to its manifest
   digest and actual phase0 bytes to phase0_checksum (in addition to file digest).
5. Hash only web/assets descendants, sorted by exact UTF8 bytes after stripping
   literal `web/`: each line is path UTF8, NUL, lowercase SHA256 ASCII, LF; terminal
   LF is mandatory per asset. Snapshot path rules make this encoding unambiguous.
6. Check signed-plan numeric range: `0 <= from_schema <= target <= 2^53-1`, target
   positive. Every other migrations entry must be a direct filename of decimal
   positive sequence, underscore, nonempty name, `.sql`. Leading-zero names are
   interpreted numerically; duplicate numeric sequences deny globally, including
   retained history. Every numbered SQL must explicitly carry Some(true), including
   history. Metadata is a policy assertion, never SQL semantic verification.
7. Sort actual numeric sequences; history <=from is permitted, none >target.
   Selected entries must exactly cover from+1 through target. Iterate actual
   entries with checked arithmetic, never allocate/loop across the numeric range.
   Empty plan when from==target is permitted. Hash S2 canonical_plan of the exact
   version1/from/target and selected ordered steps, each transactional=true.

Success exposes only selected/computed facts through getters, with private
construction and no Serialize, Debug payload projection or authority claim. Fixed
IntegrityError diagnostics carry no paths, IDs or byte values. S4 composes these
facts with the existing detached ReleaseAuthorization verifier; integrity alone
never establishes signature approval. No new dependencies or CLI changes.
