# DEV-06 — владение и интерфейсы

База 9faa5a302d0565a30c634a0612ebbe4a145cdcdd, tree 1bc13a65637d010266569d41e1f64b631a8c14a5. Продуктовые входы DEV-05 сохранены. Frozen D2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f.

| Поток | Единственный редактор |
| --- | --- |
| S1 | config/mod.rs, parse.rs, validate.rs, tests.rs, runtime lib.rs/Cargo.toml, корневые Cargo.toml/Cargo.lock/toolchain |
| S2 | Новый effective_config.rs и его компонентные тесты, contracts при обоснованной необходимости |
| S3 | Новый secret_resolver/**, тип ссылки доступен на всех ОС, файловый backend на Linux |
| S4 | Новый config_snapshot/** |
| S5 | Новые fixtures/evidence DEV-06, REQUIREMENTS_MATRIX.md и runtime/tests/dev06_config_runtime.rs |
| Chief | README, ENGINEER_PROMPT, DECISIONS, OWNERSHIP, CRITERIA, STREAM_REPORTS, HANDOFF и сводный RESULT |

Существующий loader остаётся единым источником разбора и schema/semantic validation. S1 предоставляет минимальный доступ к проверенным значениям и provenance. S2 формирует EffectiveConfig и явную классификацию static/hot по исчерпывающей таблице D2. S3 предоставляет SecretRef, SecretValue и resolver, S4 потребляет эти типы через порты startup и snapshot lifecycle. S1 единолично регистрирует модули в lib.rs.

Авторитетные CAS, обязательный аудит, credential epochs и зависимости startup представлены явными портами. Недоступные производственные зависимости возвращают состояние недоступности. Синтетические реализации находятся в тестовом контуре. Итоговый source фиксируется до полной квалификации.
