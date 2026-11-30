# DEV04 material inputs

S5 reuses the immutable independently signed synthetic DEV03 material by direct
compile-time inclusion, rather than generating signatures with the implementation
under test. Paths are relative to the repository:

- `docs/development/DEV-03/fixtures/{cases.json,payloads.rs,blobs/*,registry.json,time.txt}`:
  six valid release families and material negative variants. The original 66
  in-memory variants still execute unchanged. 53 variants also materialize on disk;
  N18–N22 represent unsafe/duplicate/prefix/type inputs and are covered by separate
  real filesystem scenarios because not all flattened entries form a real tree.
- `docs/development/DEV-03/CORRECTION-R1/fixtures/{audit_cases.jsonl,controls/cases.jsonl}`:
  all 35 signed path controls, with their original actual payload bytes,
  authorizations, independent context, external registry and trusted test time.

The test creates private temporary directories and writes these actual bytes.
It never executes synthetic binaries or migration SQL. Fixture paths containing
`fixtures` are test source locations, never silently admitted release paths.
No DB dump/credential content detector or real build provenance is inferred.

Other scenarios construct only synthetic bytes, names, links, FIFO/socket nodes
and permissions. No real credentials or candidate code are loaded or executed.
