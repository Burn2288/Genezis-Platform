# Chief addressed integration findings

These are engineering observations, not independent audit findings. No product PASS or completed qualification is inferred.

## D10-INT-01 — executed Source must be published

S4 compose-02 records successful18 addressed tests at Source a968ca6764001ef700a41c41dca2d6d4ef8ba8cc/tree94359b6a38b45eb1a6a26dadf74d293ce1ec5149. Root fetch by exact SHA returned `upload-pack: not our ref`. Until owner publishes the exact executed object/ref, this remains a raw reported outcome, not independently Git-readback-qualified composition. Current S3 file has also changed since the recorded run. Do not copy these18 as a final current Source result. Preserve the successful and failed raw logs.

RESOLVED: S4 published check/dev-10-s4-composed. Root fetched that actual ref and verified a968ca67 has exact recorded tree94359b6a. No execution was recreated. Later native-03 exactSource7210701b0a00bbd35aeb46abc315a9bfde09da0e and nine pins/raw hashes were also read back. This resolves Git publication only, not current final Source applicability.

## D10-INT-02 — fixture issuer timestamp precision before signing

At S2 ba87d4f8, fixture_now uses SystemTime nanoseconds and stamp serializes Nanos. S4 application writer stores plan.verified_at as timestamptz, re-reads six decimal microseconds, and S1 ResolvedSubject::from_applied_plan requires EXACT DateTime equality. A proof with sub-microsecond issued_at therefore cannot be persisted exactly and must fail closed; this is correct rejection, but default synthetic positive inputs will almost always fail. No native run has been claimed. Before positive PG qualification, S2 should select an explicit representable timestamp precision BEFORE signing the synthetic receipt, while retaining real server currentness checks at full available precision. S4 must continue to reject genuinely unrepresentable external evidence; do not silently round a verified proof after verification or weaken exact equality. Add a precise positive representable case and a negative unrepresentable case. This is a fixture issuer/writer compatibility correction, not a production timestamp or TTL change.

ADDRESSED: S2 7b66441f selects representable microsecond issuance before signing; S4 native-03 exact executed Source passes actual identity application and rollback. Component review03 verifies the source/tree/nine input pins, raw inventories, driver/binary hashes, one passed test, equal complete nine-table snapshots after rollback and resource cleanup. Independent final S2 negative tests/source applicability and full Session qualification remain separate gates.

## Previously resolved design conflicts

API_SEAMS V2 resolves the authentication privacy alias and approves pre-lock key preparation. S4 has corrected its privacy narrative and published a real CookiePreflight. Consumed-hash uniqueness and current source/refresh/output integration still require actual owner implementation and native observation. Initial source checkpoints are retained; all final acceptance rows remain NOT_RUN pending their actual execution.

## D10-INT-03 — synthetic connection URI in diagnostic argv

S4 native-02/COMMANDS.json line184 records the provisioning command with a complete synthetic PostgreSQL connection URI/password. The isolated containers were destroyed and these are not production credentials, but diagnostic publication must exclude connection credentials. Chief integrated that initial owner evidence before completing this separate privacy disposition; no criterion O PASS is claimed. S4 must correct the owned public-command recorder, keep actual private provisioning argv outside public diagnostics and publish a transparently redacted record with new hashes. Do not silently call redacted output the original byte sequence or alter test expectations. The original failed native outcome remains FAILED. Root will integrate the exact owner correction, not edit peer evidence under another author. The immediate message attempt returned turn-already-active, so delivery is pending; this Git finding makes the exact required correction reviewable now.

## D10-INT-04 — Windows path-key portability

Additional Root Windows check found that new proto reporting.safe_path accepts D-drive relative/absolute POSIX-looking keys and NTFS stream syntax. Native Windows joining can switch drives or name an alternate stream. The prototype's fixed three-artifact allowlist prevents those keys becoming an arbitrary read through its collector, but the generic validation API and upcoming full IO profile need explicit rejection. Actual observations are in evidence/chief/WINDOWS_PATH_FINDING_01.json. Owner S5 must fix only NEW validators and run portable minimal negatives; old validators/fixtures remain unchanged. The message attempt returned turn-already-active; no receipt is claimed. Previously passed14 portable and58 Linux checks remain their exact finite test coverage, not proof of the additional failed cases.

## D10-INT-05 — exact commit Session guard and consumed-refresh revocation

At S4 207f62e6, commit_current checks fresh subject/ingress/final proof but does not invoke S3's actual revalidate_for_commit for Session deadlines/current config/key version. Keep the actual sealed Session change in the private completion, or an equivalently closed owner-bound revalidation seal, and call the real S3 guard with actual current same-UOW sources/new DB UTC/config/prepared service immediately before the existing kernel terminal. Proof currentness alone is not Session currentness. No public bool/callback/loose binding or second commit path is authorized.

At S3 5c7ce294, revalidate_for_commit unconditionally requires unexpired ACCESS deadline for any SessionChangeKind::Revoke. That kind also represents genuine changed consumed-REFRESH reuse. An old access token can be expired while refresh authority is still valid under original hard/idle bounds; genuine verified consumed-refresh misuse must not be prevented from revoking merely by that access deadline. Keep ordinary ACCESS-authenticated revoke guards, but distinguish the sealed actual verification provenance of the denial-only reuse path. Add the precise negative/positive boundary test: access expired, hard/idle valid, genuine retained old refresh HMAC versus forged old token; only genuine changed reuse may revoke. No new Session authority/lifetime or refresh bootstrap promotion is created. This finding must be reconciled before wiring the new commit guard; it is not a request to weaken deadline checks or repeat unrelated old suites.
