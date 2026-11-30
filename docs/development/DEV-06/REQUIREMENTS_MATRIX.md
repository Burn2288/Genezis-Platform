# DEV-06 — S5 normative qualification matrix

Every group A–N is mandatory. Source preparation is not final qualification.
Actual outcomes on frozen X and exact raw-log references will be emitted separately
in evidence/final/REQUIREMENTS_RESULTS.json; missing evidence is UNAVAILABLE/NOT_RUN,
never PASS. Synthetic port success is conditional test coverage, not real authority.

| ID | Group | Normative source | Expected result | Actual on exact X | Test/evidence binding |
|---|---|---|---|---|---|
| A01 | A | deployment-config schema; BUILD_RUN_CONFIG4 | synthetic and ingress/worker/all parse with approved loader | NOT_RUN; awaiting exact X | dev06_a_h_independent_static_corpus |
| A02 | A | DEV06 sections5/6 | real file loader reads only explicit configured file; no parallel loader | NOT_RUN; awaiting exact X | API_SEAMS_PENDING |
| B01 | B | schema defaults; BUILD_RUN_CONFIG9 | every schema default and file/default/CLI provenance correct | NOT_RUN; awaiting exact X | dev06_b_all_defaults_have_independent_schema_provenance + dev06_b_c_effective_provenance_and_paths_are_not_interpolated + dev06_e_modes_are_assertions_and_listener_plans_are_consistent |
| B02 | B | DEV06 section6 | immutable typed view exposes all52 fields; digest materializes defaults without secret values | NOT_RUN; awaiting exact X | dev06_b_c_effective_provenance_and_paths_are_not_interpolated + FULL_TYPED_VIEW_AND_DIGEST_REVIEW_PENDING |
| C01 | C | BUILD_RUN_CONFIG4 | unknown/missing/duplicate decoded keys, invalid UTF8/JSON/types/null/trailing data reject | NOT_RUN; awaiting exact X | dev06_a_h_independent_static_corpus |
| C02 | C | BUILD_RUN_CONFIG4 | environment cannot override/interpolate explicit values | NOT_RUN; awaiting exact X | dev06_b_c_effective_provenance_and_paths_are_not_interpolated + ENV_OVERRIDE_PROCESS_CHECK_PENDING |
| D01 | D | BUILD_RUN_CONFIG4 | 65536 bytes accepted;65537 rejected; bounded reader consumes at most65537 | NOT_RUN; awaiting exact X | dev06_d_reader_consumes_at_most_65537_bytes |
| D02 | D | schema unbounded integer versions | all3version fields retain exact >u64 and equivalent exponent/decimal values | NOT_RUN; awaiting exact X | dev06_a_h_independent_static_corpus |
| E01 | E | BUILD_RUN_CONFIG3/5; DEV06 section6 | CLI mode equality, worker no product listener, all/ingress plans consistent; no bind | NOT_RUN; awaiting exact X | dev06_e_modes_are_assertions_and_listener_plans_are_consistent + EFFECT_TRACE_PENDING |
| E02 | E | schema health_bind constant | health127.0.0.1:8081 and invalid authorities reject | NOT_RUN; awaiting exact X | dev06_a_h_independent_static_corpus |
| F01 | F | BUILD_RUN_CONFIG4 | synthetic effectsfalse; pilot requires HTTPS/provider/operator/TLS refs | NOT_RUN; awaiting exact X | dev06_a_h_independent_static_corpus |
| F02 | F | DEV06 sections6/8 | pilot-shaped synthetic config never grants launch authority or READY | NOT_RUN; awaiting exact X | API_SEAMS_PENDING |
| G01 | G | BUILD_RUN_CONFIG4/9 | strict canonical generic refs, exact large decimal immutable versions; real UID10001/0600 positive | NOT_RUN; awaiting exact X | dev06_g_h_m_real_uid10001_resolver_filesystem_corpus + dev06_a_h_independent_static_corpus |
| G02 | G | recovery schema special grammar | nested recovery profile/policy refs preserved with matching typed resolver | NOT_RUN; awaiting exact X | dev06_g_recovery_refs_keep_their_distinct_grammar + dev06_g_h_m_real_uid10001_resolver_filesystem_corpus |
| G03 | G | BUILD_RUN_CONFIG4 | UTF8; remove exactly one terminal LF; preserve spaces and remaining LF; no invented minimum | NOT_RUN; awaiting exact X | dev06_g_h_m_real_uid10001_resolver_filesystem_corpus |
| H01 | H | BUILD_RUN_CONFIG4 | size8192 raw bytes accepted;8193 rejected; invalidUTF8 rejected | NOT_RUN; awaiting exact X | dev06_g_h_m_real_uid10001_resolver_filesystem_corpus |
| H02 | H | BUILD_RUN_CONFIG4 | owner10001 and exact0600; wrong owner/mode,dir,FIFO,socket,symlink,missing reject before data open | NOT_RUN; awaiting exact X | dev06_g_h_m_real_uid10001_resolver_filesystem_corpus + PRE_DATA_OPEN_TRACE_PENDING |
| H03 | H | BUILD_RUN_CONFIG4 | root/ancestor/final escape and real child mount crossing reject; no fallback | NOT_RUN; awaiting exact X | dev06_g_h_m_real_uid10001_resolver_filesystem_corpus + ANCESTOR_AND_ROOT_NEGATIVES_PENDING |
| H04 | H | BUILD_RUN_CONFIG4 | metadata replacement/short read/IO failure fail safely with no partial value | NOT_RUN; awaiting exact X | S3_PRIVATE_TESTS + EXTERNAL_RACE_IO_PENDING |
| I01 | I | BUILD_RUN_CONFIG4 | cache key ref+version; TTL60s including expiry boundary; no cross-version stale value | NOT_RUN; awaiting exact X | dev06_i_real_cache_expires_without_extending_on_hit + dev06_g_h_m_real_uid10001_resolver_filesystem_corpus + S3_PRIVATE_BOUNDARY_TESTS |
| I02 | I | BUILD_RUN_CONFIG4/9 | explicit revoke evicts immediately; old epoch denied despite cache; binding/version independent | NOT_RUN; awaiting exact X | dev06_g_h_m_real_uid10001_resolver_filesystem_corpus + INDEPENDENT_CURRENT_BINDING_REVIEW_PENDING |
| J01 | J | BUILD_RUN_CONFIG9 exhaustive classes | 52field classification HOT4/FIXED2/CAS1/STATIC45; unknown field closes | NOT_RUN; awaiting exact X | dev06_b_j_all_effective_field_classes_match_independent_table |
| J02 | J | BUILD_RUN_CONFIG4/9; current-config-source schema | strict newer version and correct parent; equivalent math versions not newer | NOT_RUN; awaiting exact X | dev06_j_exact_versions_and_complete_hot_static_comparison + S4_PRIVATE_PARENT_TESTS_REVIEW_PENDING |
| J03 | J | BUILD_RUN_CONFIG9 | static changes pending restart; fixed edits reject; no effectsfalse->true hot privilege escalation | NOT_RUN; awaiting exact X | dev06_j_exact_versions_and_complete_hot_static_comparison + S4_PRIVATE_TESTS |
| J04 | J | DEV06 section8 | both authoritative CAS and mandatory audit required; unavailable production ports deny publication | NOT_RUN; awaiting exact X | S4_PRIVATE_TESTS + REAL_INSTALLED_RELEASE_PREPARATION_PENDING |
| K01 | K | BUILD_RUN_CONFIG4; DEV06 section8 | failed validation/CAS/audit/resolution leaves prior immutable snapshot/old handles unchanged | NOT_RUN; awaiting exact X | dev06_k_l_invalid_config_precedes_unavailable_release_and_snapshot_stays_empty + S4_PRIVATE_TESTS + REAL_PREPARED_SNAPSHOT_PENDING |
| K02 | K | DEV06 section8 | single atomic publication; concurrent readers observe old or complete new snapshot | NOT_RUN; awaiting exact X | S4_PRIVATE_TESTS |
| L01 | L | DEV06 startup sequence | parse->validate->release->secrets->future prerequisites; earlier failure prevents later calls | NOT_RUN; awaiting exact X | dev06_k_l_invalid_config_precedes_unavailable_release_and_snapshot_stays_empty + S4_PRIVATE_TESTS + REAL_RELEASE_SECRET_ORDER_PENDING |
| L02 | L | BUILD_RUN_CONFIG5; DEV06 section8 | absent DB/ConfigRevision/CAS/Registry/OP/clock/audit/epochs = unavailable, not READY | NOT_RUN; awaiting exact X | S4_PRIVATE_TESTS + REAL_PREPARED_SNAPSHOT_PENDING |
| M01 | M | BUILD_RUN_CONFIG4/9 | safe Debug/errors for config/ref/value/resolver/snapshot; no raw private key/path/secret | NOT_RUN; awaiting exact X | dev06_m_static_debug_and_errors_never_retain_private_markers + dev06_g_h_m_real_uid10001_resolver_filesystem_corpus + SNAPSHOT_EXTERNAL_PENDING |
| M02 | M | DEV06 section7 | never publish resolved bytes or hashes; guard subprocess output before persistence; traces omit data buffers | NOT_RUN; awaiting exact X | privacy.py + check_secret_environment.py + EFFECT_TRACE_PENDING |
| N01 | N | DEV06 section10 | clean release locked Rust1.85 and all209 old names + all new cases | NOT_RUN; awaiting exact X | FINAL_EXACT_X_PENDING |
| N02 | N | DEV06 section10 | reuse unmodified DEV05R1 runner;89+9+31 and66/35/151/12/86/106 and49 | NOT_RUN; awaiting exact X | FINAL_EXACT_X_PENDING |
| N03 | N | DEV06 section10/14 | frozen D2/main and all source entries path/mode/type/blob preserved; only allowlisted outputs | NOT_RUN; awaiting exact X | FINAL_EXACT_X_PENDING |
| N04 | N | DEV06 sections10/12 | no payload/SQL execution/network/listeners by tested config path; no authority fabrication | NOT_RUN; awaiting exact X | FINAL_EXACT_X_PENDING |
