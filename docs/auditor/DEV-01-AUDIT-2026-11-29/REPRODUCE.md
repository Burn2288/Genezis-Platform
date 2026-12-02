# Воспроизведение аудита DEV-01

Все данные синтетические. Проверяемый source: `a32fd788b43bff19634e12fd5e50f46c78a7f331`; source tree: `b7d11f4d31e9325cfc65150d4fe3a4327bb34be4`. Delivery: `9c2ced67102c9bd90657e7577ba5e7a04e3b966e`.

## Чистый прогон исходного кандидата

Аудитор прочитал и запустил неизменённый `docs/development/DEV-01/evidence/run_checks.py` из X. Runner сам выгружает точный git archive X в новый каталог и использует отдельный пустой target. Фактическая команда:

```sh
python docs/development/DEV-01/evidence/run_checks.py \
  --repo /workspace/scratch/79af9559e060/dev01-audit-subject \
  --source-sha a32fd788b43bff19634e12fd5e50f46c78a7f331 \
  --source-tree b7d11f4d31e9325cfc65150d4fe3a4327bb34be4 \
  --output /workspace/scratch/79af9559e060/dev01-audit-work/replay \
  --cargo-bin /workspace/scratch/79af9559e060/dev01-audit-work/tools/cargo/bin \
  --cargo-home /workspace/scratch/79af9559e060/dev01-audit-work/tools/cargo \
  --rustup-home /workspace/scratch/79af9559e060/dev01-audit-work/tools/rustup \
  --qualification-authorized
```

Пути локальные и могут быть заменены на пути нового аудитора. Git repository должен содержать X и указанный runner. Rustup minimal toolchain — 1.85.0; инструмент установлен из официального архива rustup 1.28.2 с проверкой опубликованного SHA-256. Результат exit0, 11 шагов, 17 Rust-тестов. [Метаданные выполнения](evidence/replay_execution.json) содержат шаги, stdout/stderr hashes, source archive/runner/input-manifest digest и размеры. Все 22 сырых журнала независимого прогона сохранены рядом в `evidence/replay_logs/`. Имя статуса исходного инженерного runner сохранено как raw result; вердикт аудитора находится в AUDIT_REPORT.md и отличается от статуса runner.

Source/X и delivery/D независимо проверены через Git-объекты и SHA-256 всех 1873 входов и 22 инженерных журналов. Перечень 24 добавлений и результат по пяти компонентам находятся в `source_delivery.json` и `component_integration.json`. Проверка предка выполнена после догрузки достаточной истории; неполный shallow checkout не трактуется как отсутствие предка. S5 с финальными отчётами сравнивается с D, остальные части — с X.

## Предметные контрпримеры

Файл [probe_cases.json](evidence/probes/probe_cases.json) содержит 12 полных входных JSON-документов с ожидаемым решением и пояснением. Исходник [probe.rs](evidence/probes/probe.rs) читает документы по одному на строке и вызывает именно `genezis_runtime::config::from_bytes`. Он компилируется вне workspace с `--extern` на rlib, уже построенную при locked-тестировании X; Cargo.toml, Cargo.lock, продуктовый код и тесты кандидата не изменяются.

Для повторения после указанного чистого прогона:

```sh
python docs/auditor/DEV-01-AUDIT-2026-11-29/evidence/probes/run_probes.py \
  --replay /path/to/new/replay \
  --cargo-home /path/to/cargo-home \
  --rustup-home /path/to/rustup-home \
  --output /path/to/new/probe-output
```

Требуются Python с `jsonschema==4.26.0` для независимой формы и Node с WHATWG URL API для проверки origin. Эти инструменты — аудитные, не зависимости продукта. Исходный аудит использовал exact Decimal parsing и отдельное правило integral Decimal, чтобы избежать округления числа самим Python-validator. Значения u64+1 читаются как точный Python int. Схема берётся из копии X, не из изменённой ветки. Сравнение origin выполняется без сети/DNS/TLS.

Ожидаемый результат для исходного X: **exit1**, 6/12 решений совпадают, 6/12 воспроизводят два finding. Это ожидаемый результат отрицательной аудиторской квалификации, не сбой harness. После коррекции эти шесть расхождений должны исчезнуть; если интерфейс числовой версии меняется, адаптация harness должна быть явно отмечена и не менять смысл проверок.

Фактически выполненная первоначальная компиляция harness: `rustc +1.85.0 --edition=2024 probe.rs --extern genezis_runtime=<единственная rlib из replay/target/debug/deps> -L dependency=<тот же каталог> -o <внешний probe>`. Воспроизводимый wrapper дополнительно исполнен поверх того же неизменённого X; результаты сопоставлены с первоначальными stdout.

Нормативные внешние источники проверены 2026-11-29 UTC: [JSON Schema 2020-12 §4.2](https://json-schema.org/draft/2020-12/json-schema-validation#section-4.2), [WHATWG host parser](https://url.spec.whatwg.org/#concept-host-parser) и [origin](https://url.spec.whatwg.org/#concept-url-origin). Проектные критерии берутся из закреплённых в AUDIT_REPORT.md версий.
