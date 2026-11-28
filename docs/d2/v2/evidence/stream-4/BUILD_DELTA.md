# D2-R1 build delta

A09/A10 · Stream 4. Выбран единый профиль OPS-DAILY-UTC-1 по рабочему решению главного инженера под OWNER_DELEGATION. Daily encrypted backup 00:00 UTC, rolling 30 дней, RPO24h. Support Monday–Friday [07:00,15:00) UTC. RTO4 рабочих часа внутри этого окна. Hourly/RPO1h/local10–18 — исторические альтернативы v1.

Новые канонические файлы: 14_OPERATIONS.md, BUILD_RUN_CONFIG.md, schemas/deployment-config.schema.json, schemas/release-manifest.schema.json. Backend — Rust2024 modular monolith с ingress/worker/all/migrate/config-check режимами. Mini App — static React/TypeScript/Vite bundle; единственный backend API, same-origin static serving. Typed config загружается из одного JSON с явными CLI selectors и закрытыми secret references. Все будущие команды являются спецификацией интерфейса, без реализации или запуска.

Редактор проверяет clean checkout → build outputs → migration → synthetic startup → probes → upgrade/rollback. Authority: CHIEF_ENGINEER_UNDER_OWNER_DELEGATION. Реальные лица, домены и credentials — deployment inputs с fail-closed валидацией.

Final local files now provide selected BUILD-STACK-1 and normative OPS-DAILY-UTC-1. Dependency pins are selected compatibility coordinates, not a current-security assertion. Primary release references for subsequent implementation verification: https://blog.rust-lang.org/2025/02/20/Rust-1.85.0/ ; https://nodejs.org/en/blog/release/v22.14.0 ; https://www.postgresql.org/docs/release/16.8/ ; package coordinates are resolved by npm/package-lock and crates.io/Cargo.lock during separately authorised implementation. Primary release existence verified 2026-11-28 UTC: Rust1.85.0/Rust2024 and PostgreSQL16.8 via web primary pages; Node22.14.0 via HTTPS200 primary release page. This confirms release identity only, not current patch fitness.

Validation: JSON Schema2020-12 meta-validation passed for two new schemas. Release compatibility additionally requires schema_min<=migration_target<=schema_max, unique file paths, no traversal/symlink and actual file digest verification; these cross-field/file checks are normative CLI verifier rules. Config format requires URI/date-time format-aware validator and duplicate JSON key rejection before schema validation.

Config examples (schema validation passed; second rejected for synthetic external effects):
```json
{
  "valid": {
    "deployment_id": "synthetic-deployment-1",
    "region_id": "synthetic-region-1",
    "config_version": 1,
    "environment": "synthetic",
    "process_mode": "all",
    "database_ref": "file:///synthetic_db",
    "secrets_root": "/run/secrets/genezis",
    "public_origin": "http://127.0.0.1:8080",
    "assets_dir": "/opt/genezis/release/web",
    "migration_dir": "/opt/genezis/release/migrations",
    "external_effects_enabled": false
  },
  "invalid": {
    "deployment_id": "synthetic-deployment-1",
    "region_id": "synthetic-region-1",
    "config_version": 1,
    "environment": "synthetic",
    "process_mode": "all",
    "database_ref": "file:///synthetic_db",
    "secrets_root": "/run/secrets/genezis",
    "public_origin": "http://127.0.0.1:8080",
    "assets_dir": "/opt/genezis/release/web",
    "migration_dir": "/opt/genezis/release/migrations",
    "external_effects_enabled": true
  },
  "invalid_expected": "schema rejection: synthetic effects must be false"
}
```
