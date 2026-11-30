# DEV-05 — установленный верификатор релиза

DEV-05 добавляет офлайн-проверку фактических файлов релиза через установленный экземпляр `genezis-core`. Пакет продолжает задачу 2 дорожной карты.

```text
genezis-core artifact verify --manifest release.json --authorization AUTH_FILE --release-trust /absolute/path
```

Нормативная база — Frozen D2, commit `5d1c3262e936c5a2bb3f8cdb1743cee099103842`. Аудиторская база — `40edefad9af396fe3069ccf20a531149f1bbb1f1`, tree `9e329b69d7c1ddffd0ae328e0fb0e7633a3ba2bc`. Рабочая ветка — `dev/dev-05-installed-verifier`.

- [Полное назначение](ENGINEER_PROMPT.txt)
- [Решения и владение](DECISIONS.md)
- [Принятый контракт release trust](../../d2/v2/RELEASE_TRUST.md)
- [Приёмка DEV-03 и DEV-04](../../auditor/DEV-03-04-INDEPENDENT-ACCEPTANCE-2026-11-30/AUDIT_REPORT.md)
