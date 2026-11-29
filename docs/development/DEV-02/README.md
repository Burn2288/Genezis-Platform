# DEV-02. Проверка ReleaseAuthorization

База `e9c410e2e59bb1272b1ad9c34f4601832aba1a1b`, tree `7eca6be588dde316503c471dd390278133bfb132`. [DEV-01 принят Главным аудитором](../../auditor/DEV-01-REAUDIT-2026-11-29-R1/AUDIT_REPORT.md).

Решения по реализации приняты актором `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`. Контракт задают [RELEASE_TRUST](../../d2/v2/RELEASE_TRUST.md), [BUILD_RUN_CONFIG](../../d2/v2/BUILD_RUN_CONFIG.md) и закрытые схемы ReleaseAuthorization и trusted issuer registry.

Внутренний компонент получает четыре отдельных входа: недоверенный документ, текущий доверенный snapshot issuer registry, ожидаемый release-контекст и доверенное UTC-время с состоянием определённости. В синтетическом контуре реестр и время предоставляет тестовый код за этой границей. Свойство trusted относится к происхождению данных у вызывающего кода. Само чтение JSON это происхождение не подтверждает.

Канонизация покрывает RFC 8785 JSON всех подписанных полей, кроме signature. Точные целые подписанного документа ограничены безопасным диапазоном схемы. Версия реестра сравнивается без ограничения u64. Для Ed25519, JCS и SHA-256 используются закреплённые D2 версии. base64 0.22.1 проверяет unpadded base64url, chrono 0.4.39 даёт календарный разбор UTC. Совместимость закреплённого набора подтверждается чистой сборкой Rust/Cargo 1.85.0.

Тип результата подтверждает только совпадение с переданными доверенными входами при этом вызове. Полные payload/layout, установленный host verifier, provisioning, привязка реальных файлов и БД, InstallationPermit, startup и CLI artifact verify относятся к последующему объёму задачи 2.

| Поток | Физическое владение |
| --- | --- |
| S1 | Корневой Cargo.toml, Cargo.lock и необходимые настройки сборки |
| S2 | crates/contracts/** |
| S3 | crates/runtime/Cargo.toml, crates/runtime/src/lib.rs и apps/core/** при необходимости |
| S4 | crates/runtime/src/release_authorization/** |
| S5 | crates/runtime/tests/dev02_release_authorization.rs, fixtures/** и evidence/** этого пакета |

Главный инженер интегрирует результаты и владеет текущими указателями и handoff. Используются пять существующих потоков. Дополнительные ИИ, субагенты и агентные reviewers не допускаются.
