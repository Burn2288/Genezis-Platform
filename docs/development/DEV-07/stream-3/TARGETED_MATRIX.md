# S3 targeted requirement matrix (not full A–R qualification)

| Requirement/source | Expected | Actual / evidence |
|---|---|---|
| BUILD_RUN_CONFIG§6 schema0/phase0 | no serve; phase0 not sequence1 | real empty and phase0-empty ledger current0; final-pg/stdout |
| verified range + trusted history | range necessary, no unknown history | real current1 valid; separately signed min2/current1 denies; unknown future row inside manifest max denies; signed-range/stdout |
| ledger prefix/drift/duplicates | reject without mutation | real PG gaps/checksum drift/corrupted duplicate fixture; final-pg/stdout |
| SchemaMigration UTC/status | reject contradictions/nonfinite | real IN_PROGRESS with infinity fails; native unit timestamp/status coverage |
| stale / current progress | all progress denies, stale not age policy | real lock/no-lock cases; live lock blocks even uncommitted marker invisible |
| deployment+lane30s | contend same, independent other, release | real30.004s timeout, second namespace, reacquisition; final-pg/stdout |
| SQL+success metadata atomic | both commit or full step rollback | actual committed table and APPLIED row; duplicate CREATE step2 leaves neither table2 nor row2, prefix1 retained |
| exact signed plan | only selected suffix bytes executable | closed actual verification + actual hash/path binding; native unit from/target/history boundary; no unsigned caller input |
| transaction/nontransactional guards | close before operation | real signed COMMIT fixture ->TransactionControl/empty ledger; native lexer + false-flag predicates; signed-control/stdout |
| unavailable authority | no production writes | production_denial_fixture calls exact immediate closed function on actual DB |
| SQL grammar limits | no arbitrary SQL safety claim | CREATE TABLE fixture grammar only; quotes/dollar/nested comments tested; no parser dependency |
| build policy | feature absent default, debug-only | default/build logs; expected release compile_error log |
| privacy / cleanup | no DSN/password/private key export | guarded child output, private volumes excluded and removed; clean zero container/volume inventories |

S3 ordinary test inventory consists of10 actual native migration tests; the early
pure-source extraction is superseded by the native target and is not added to the
count. SQL/lock/transaction claims above use real PostgreSQL, not mocks. Mutating
fixture/operator states do not grant any installation/maintenance authority.
Full workspace/legacy/startup acceptance and independent audits: NOT_RUN by S3,
assigned to S5/Chief/auditors respectively after exact source freeze.
