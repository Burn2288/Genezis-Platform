# Chief integration requirement: newly discovered S2 isolated names

Actual corrected S2 source adds two ignored test names:

- postgres::inspection::tests::real_postgres_r1_catalog_capture_and_additive_structure_drift
- postgres::inspection::tests::real_postgres_r1_declared_empty_schema_contract

The existing full runner executes the old S2 operator ignored name, while its receipts must prove every discovered ignored name actually ran. The current R1 composition matrix executes a different test target. Therefore both new S2 names must be executed in the full exact-source qualification, not merely cited from earlier targeted evidence or excluded from discovery.

Chief explicitly authorizes S5 as sole editor of `docs/development/DEV-07/qualification/s2_operator.py` for this necessary integration. Preserve the existing old S2 invocation and its meaning. Reuse its isolated server-local operator harness, explicitly create the two fresh named disposable databases, execute each new exact name once with raw exits/logs and source/binary bindings. This remains operator/direct-driver coverage, not S1 TLS/admission authority. No production credentials/data or new executor authority is involved.

Update already S5-owned finite inventory, receipts, runner/collector checks as needed: exact extra command/output paths, actual ignored-name Counter, cleanup and positive plus tamper rejection proofs. Keep every old execution and assertion. Do not ignore the two names or satisfy them using fabricated counts. This is completion of the already required discovered-name coverage, not a new acceptance scope.

No other ownership changes. Chief retains startup ownership after owner-directed S4 exclusion. Full CI still waits for final integration and exact source/control freeze.

Implemented disposition: S5 provides `r1_suite.py --operator-only` using the existing Environment/operator approach, with both fresh databases and exact calls; the old s2_operator.py and old invocation remain unchanged. The added physical-path permission was optional, not a requirement to edit an otherwise unchanged helper. Actual operators passed separately and receipts/inventory/collector now bind their two names. Chief accepted the package at53d98866 and verified its actual facts read-only.
