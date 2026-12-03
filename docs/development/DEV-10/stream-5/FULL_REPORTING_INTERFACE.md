# S5 full reporting checkpoint — implementation, not qualification

Normative readback: Chief c5e9008615b7cb9d5829a46e0721d9c2d3e5ce1c API_SEAMS V3 and INTEGRATION_FINDINGS. Full H9 baseline727ee179efd78ce10e06d18e231d5b44d88e395a; frozen D2 unchanged. This supersedes the old INTERFACE remaining-reporting list; the original prototype remains separately described there.

Exact implemented/tested source ba2dff93de7a2b96739306f42dd35b574983804c, tree c3d6e1d4a8d4f1d87c552a3ba8e98757ebee7119. Raw argv, actual exits, stdout/stderr, consumed pins, complete inventory digest and prior failed preflights: evidence/full-reporting-preflight-01/. All43 full-interface and60 proto checks pass at this source. These are synthetic utility checks, not product qualification. Prior40/58 references apply only to their earlier exact code. D10INT04 ADS correction is still pending at THIS checkpoint.

## Callable Python surface

All modules below are under docs/development/DEV-10/qualification. Standard library only, unchanged old Python loaded by exact verified path.

- dev10_source.scope(repo, source, reviewed=None) -> complete tracked mode/type/blob inventory and exact reviewed H9 delta; clean HEAD, H9 ancestry, D2 tree, protected old files, no in-Source control. pins/imports bind actual bytes, workflow and import closure. Git keys remain POSIX, filesystem paths native.
- dev10_control.propose(repo, source, inv) -> PROPOSED_NOT_FROZEN full control. validate_source_binding(repo,binding) verifies complete input inventory/pins/imports/workflow; validate(repo,binding) requires canonical frozen full control plus genuine fresh inventory/native contract. No freeze CLI. Missing driver/observer/contract closes admission.
- dev10_inventory.py explicit CLI builds --locked --no-run and lists actual binaries, including old four profiles plus identity module/native. No discovery or product bodies were executed in this checkpoint.
- dev10_dev09_adapter.load/propose/collect: only source_tree metadata hooks of exact H9 old modules are replaced. DEV09 producer/consumer semantics stay byte-identical. Old-body run must execute on actual Source10, never substitute historical C3 readonly. Receipts identify old blobs/current input inventory. Old giant JSON remains original bytes with unchanged original consumer; no new metadata size cap applies to it.
- dev10_run.run(repo,binding_path,output): one authorized frozen Source10 body path, actual DEV09 child, locked build, new identity module and native driver; safe failure retains first child failure including cleanup errors. No arbitrary product execution API from synthetic controls.
- dev10_collect.metadata(output,binding,synthetic=False): finite hashes/root metadata/rows. Full validate requires actual old semantic collector and independent native observer. Raw old RESULT counters are read from their addressed raw result, not compact manifest. New small root metadata uses duplicate-key-rejecting codec. stage preserves finite original raw bytes in official artifact; no giant nested metadata copy/chunking.
- dev10_selfcheck.check(output,binding,synthetic=False): twelve package-corruption controls, no product rerun. Synthetic mode is internal API only and cannot claim PASS.
- dev10_reader.read_artifact(repo,output,binding,synthetic=False): portable source/control/artifact METADATA reader, explicitly SEMANTICS_NOT_CLAIMED. CLI requires frozen binding. It does not create FIFO, need WSL or compare historical checkout paths. Windows execution of this new full reader is NOT yet qualified; full legacy semantic collector remains separate.
- dev10_diagnostics.publish: finite safe partial publisher; private/unlisted/symlink/nonregular/false-ready/malformed payload yields metadata only. Invalid control exports no payload. Fixed error class/step/exit/count, no exception text. Raw private snapshots/DSN/credential/verifier values must never enter the publish tree.

Workflow .github/workflows/dev10-qualification.yml is gated to auditor/dev10-approved-qualification, external control and exact Source/executed-workflow bytes; full runner, independent collector and fixed pre-run failure fallback. No dispatch, Source/Control freeze, full CI, merge or deployment performed by S5.

## Remaining / closed gates

Full reporting infrastructure is implemented and synthetically exercised, but product integration is incomplete. Native contract, independent dev10_native_facts.py and crates/runtime/tests/dev10_identity_real.rs await the exact callable positive S4 Registry/Dispatcher facade/schema/descriptors and safe operation/observation contract. No fabricated native contract or success stubs. S4 commit guard/reuse corrections remain prerequisites. Initial actual-driver design can use only published closed APIs.

Private same-primary complete snapshots must be compared inside the native process. Publish only bounded nonsecret facts/counts/hash references, never provider_subject/access or refresh verifier hashes, cookie/token/key or actual connection argv. D10INT03 remains OPEN; peer traces are not copied as safe evidence and criterion O is NOT_RUN.

No new locked/product/PG run, full inventory execution or A–R PASS here; S remains NOT_RUN until actual Delivery applicability. All19 A–S rows remain NOT_RUN; achieved_level=NONE; production_ready=false. Chief owns final Source/control/freeze. Existing DEV01–09 evidence/counters remain historical and unchanged.
