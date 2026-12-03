# DEV-09 decisions

1. Owner-supplied new directive authorizes DEV09 and limited DEV08 continuation. Older chat snapshot remains historical and is not rewritten into final PASS.
2. Base the new branch on exact H8, not main or X8 alone: retain every X8/D8/H8 entry and all historical evidence. Frozen refs remain fixed.
3. New command_dispatch module uses existing pinned dependencies; no dynamic plugin loading, arbitrary closures as authority, or production handler activation. Registry trusted composition and mandatory policy enforce one route.
4. Registry identity includes manifest, child operation and explicit contract version, per D2 08 section 8. Duplicate/conflicting generation is rejected atomically; no fallback or silent handler overwrite. In-flight generation semantics and current policy checks must be explicit.
5. Product and OP remain distinct; absent authority denies before execution. Closed synthetic commands are confined to existing nondefault debug/Linux harness. They prove mechanics, not production readiness.
6. S5 adds qualification to existing DEV08 programs unchanged. Source, external Control, raw Delivery and report Handoff have separate roles. NOT_RUN is never PASS. Full integrated locked CI only after exact candidate/control freeze.

7. Exact transaction attribution: register actual dev08.fixture.create.v1/update.v1 as synthetic Registry children, not alias arbitrary DEV09 IDs. Existing DEV08 bytes unchanged. New extension witness is independently registered read callback dev09.fixture.extension.v1. See API_SEAMS.
8. MOD06 activeRegistry/execution vs MOD08 descriptor/transport/internalwriter are distinct roles per architecture section6; frozenD2 not edited.
