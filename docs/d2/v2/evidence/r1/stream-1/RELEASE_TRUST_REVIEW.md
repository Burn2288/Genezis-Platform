# Bounded release/custody review

S4 reviewed 2bf8cbb9a533a0acb091c08fec9721b115ad2231; chief custody ADR 5ab1c8abdded9347c9df9afc81d1693b2ea48848. Runtime NONE. Новых детей нет; все ранее назначенные завершены.

**S1-RELEASE-01: DOCUMENTARY_CLOSED в данном predicate.** RELEASE_TRUST §Exact digest and plan буквально требует signature/trusted key check before any supplied binary or SQL и installed trusted verifier not candidate binary. §Trusted release approval задаёт external immutable --release-trust, provisioned identity/version/current revocations, current ReleaseSigner+deployment/channel scopes. Installation trust и permit отдельно связаны с exact release authorization/phase0/full plan. Поэтому counterfeit bundle с собственным verifier или self-signed registry не проходит admission даже при recomputed hashes. Реальное provisioning host verifier/trust root остаётся проверяемым deployment input, не исполняется в D2.

[Норма pre-execution](https://github.com/Burn2288/Genezis-Platform/blob/2bf8cbb9a533a0acb091c08fec9721b115ad2231/docs/d2/v2/RELEASE_TRUST.md) имеет приоритет над сокращёнными CLI walkthrough. Clean-source→trusted verifier→current signed manifest/plan→independent installation permit→phase0→transactional migrations→READY→disable installer→temporary maintenance upgrade/authorized compatible rollback предметно замкнут на уровне архитектурных authority boundaries. Digest/signature negative fixtures и полный cleanroom invocation validation принадлежат S4/S5.

**S1-NONCE-01 CLOSED_OWN_SYNC:** удалена ссылка на второй NonceAllocation writer. 8 application tables, signed external records, S3 projection отличаются от17 total types; project/external inventory не смешан.

**S1-CUSTODY-TTL-01 ALIGNED_S1:**300s validity/60s scan/360s hard live purge,37d minimal tombstone conditional GC,30d backup. Прямой source ADR записан в Q13/registry, альтернативный24h срок исторический. До актуального S4 TTL среза остаётся PENDING_S4_ALIGNMENT, не общий closure.

Checked payload содержит нормативные ссылки и synthetic controls, без secrets/personal values; exact hashes/destination в manifest. Reviewer verdict: OWN_ARCHITECTURE_DELTA_DELIVERED, final common SHA review pending.
