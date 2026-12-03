# S4 transferred-owner application receipt / S3 contract

Chief explicitly transferred sole editing of the three listed paths from S5 to S4 for this change. Existing branch dev/dev-08-stream-4 continued; no broad S5 merge or foreign file restoration. Exact consumed S5 source `53321a298cf214848d6a342cb950089f0875f3f1`, tree `39e9e84f346df286ccf6e5faf6e97ffe646512e2`, delivered by S5 `815feb779fd82ee16294dcbd045a46f1e3b824a6`. Only those three source paths restored from the exact source. Applied S4 proposal `d22ff8f4ffdaf44ea5765127be7be03684fc7676` / DRIVER_OBSERVATION.patch SHA256 `60a26954468a7623d0bbd2fb459802e997be1a06d9b1d1f7212a07e50f6d08d3`. Driver/fixture hunks applied directly; inventory hunk rebased by retaining S5's deferred-commit-denial setup entry and adding observe-only before/after policy.

## Preserved and changed

All33 native cases retained with original order/IDs/assertions; only G-original-replay adds pause_before_group=2 and operator_action=observe-only. In particular L-deferred-commit-rejection is byte-semantically unchanged, still CommitRejected/zero results/unchanged=true with real deferred23514 trigger setup. Driver deferred trigger reset/setup lines and inventory deferred-commit-denial log entry remain exactly as in S5. Existing ACK-loss+authorized replay work is unchanged. Old39 programs, facts checker, product sources, Cargo/vendor,main,frozenD2 untouched.

Backend absence observer now has one monotonic absolute5s budget,<=60 probes and per-query/process timeout=min(1s,remaining). No query begins with<1ms remaining. SQL uses the existing env.run API with its actual exit/elapsed bookkeeping, server statement_timeout floored to remaining milliseconds, psql quiet count-only output and publish=False. This avoids a fresh120s wait on each env.sql call without editing the accepted Environment. Probe failure persists count:null/elapsed then propagates; success requires final count0 before absolute deadline. Docker/process termination is not claimed instantaneous server cancellation; server statement_timeout independently bounds SELECT and ordinary outer resource cleanup remains mandatory.

## Contract consumed by S3 (facts checker remains S3-owned)

- BACKEND_ABSENCE remains a list. Each started probe has attempt(int),count(int or null on failure),query_timeout_seconds(relative capped float rounded6dp),elapsed_seconds(nonnegative monotonic-relative float rounded6dp,including query wait). No raw absolute monotonic value or secret data. Checker should validate successful evidence has finite nonnegative/nondecreasing elapsed within5s with rounding tolerance,<=60 probes,positive timeout<=1s and remaining budget (rounding tolerance),and final count0; failed/null/timed-out probe cannot qualify. Final assertion includes persistence overhead; no PASS once deadline expires.
- G-original-replay pauses before final group2. At the same existing native phase barrier driver records full operator-before and operator-after snapshots, performs no SQL mutation under observe-only and creates no operator-change output/log. Inventory declares those snapshots and only before/after logs. Existing snapshots follow the same independent full ordered-row SQL as other operator barriers.
- S3 must require operator-before==operator-after==final after, complete exact columns/same DB identity, original receipt/result/version and no duplicate atomic set. Source preserves all previous outcomes and error expectations; no new caller authority or synthetic success. Integrate S3 checker change before full qualification; this source change alone is not an executed stronger replay proof.

## Static verification only

Both Python files parsed with ast.parse. Parsed JSON contains33 unique-preserved case positions and semantic equality to all old cases except the two declared G fields. Deferred setup/reset/inventory source lines compared exactly against S5. No module import/execution, tests,native,SQL,CI or full qualification. git diff checks only. No execution credit or independent audit PASS. S4 stops/IDLE after publication; actual full run follows Chief final integration/freeze.

| Path | Consumed S5 blob | Consumed SHA256 | New SHA256 |
| --- | --- | --- | --- |
| `docs/development/DEV-08/qualification/dev08_native_driver.py` | `889112f83dfbc3e6b70069884c993255968c941f` | `a04b603725d293e802609a211127b1b9573e0b18b308bd63cc3eab7aa61ae1bb` | `79801f50477f7df358972542478ce63181bfa866246f09a4056b9a930475c5fc` |
| `docs/development/DEV-08/qualification/dev08_inventory.py` | `3ae15dd48c021523d3b7f058922006f30cff7771` | `d1fe99f5b12aea3233e55b92462d5e7b0fda70c0f4999bb0b16ba526334b104b` | `9d49b947d7e397656ad09e4602f9122afadb2d01f5a28f20a53ea48d5ef0b289` |
| `docs/development/DEV-08/fixtures/native_cases.json` | `f4ee778bc406bfb34ccc35b75b60b7a183649038` | `548d38b5bf53730e2cac1e261e0d3aef0ed904d44124931bd02033f197e887e7` | `5f76ed26de18f4cd8c21f787a4a65bb4d19bd30ab98800794aeafe0d0083e39f` |
