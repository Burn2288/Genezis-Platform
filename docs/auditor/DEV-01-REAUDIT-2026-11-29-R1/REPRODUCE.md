# Воспроизведение DEV-01-R1 реаудита

Точные subject: X′ `628af18056dfcfc08846f548ce890a5feec5dead`, tree `e72fe556c601249e9b7776d79383e8e9935d44d6`; D′ `8df0d9d62f708e18dd28e694ce4bded86b760d28`, tree `76a11e9cdb36629193ddbdb2e11a095a9b5b8865`. Результат: [AUDIT_REPORT.md](AUDIT_REPORT.md). Данный каталог добавляет только аудиторские материалы.

## Среда

Linux x86_64 GNU, Rust/Cargo 1.85.0, Python 3.11+ (Decimal, tomllib), Node с URL. Точные фактические версии/команды/exit codes находятся в [replay_execution.json](evidence/replay_execution.json), [RESULT](evidence/replay/RESULT.json) и [origin oracle](evidence/semantic/origin_oracle.json).

У аудитора toolchain установлен отдельно в `/workspace/scratch/ecc0f6923fae/audit-toolchain`, cargo/bin содержит rustup shims. SHA-256 официального rustup-init: `b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55`. Результат сверки сохранён в evidence/environment.json. Эта ссылка на конкретно использованный installer не требует, чтобы будущая версия rustup-init имела тот же digest.

Пути ниже — фактические пути аудиторского запуска; на другой машине заменяются абсолютными путями к checkout/toolchain и **новым отсутствующим output-каталогам**. Не запускать поверх опубликованных доказательств. Repo должен содержать X′, D′ и base `a71eb3e0cbef12a4dc711a72eda8827dfb6470c7`.

## 1. Clean квалификация точного X′

Исполняемый runner берётся из X′, проверяется им самим по байтам против указанного checker-sha, извлекает Git archive X′ и создаёт новый пустой target. В рабочем checkout D′ этот runner имеет те же байты.

```bash
python3 docs/development/DEV-01/CORRECTION-R1/evidence/run_checks.py \
  --repo /workspace/scratch/ecc0f6923fae/genezis-audit \
  --output /workspace/scratch/ecc0f6923fae/reaudit-clean \
  --cargo-home /workspace/scratch/ecc0f6923fae/audit-toolchain/cargo \
  --rustup-home /workspace/scratch/ecc0f6923fae/audit-toolchain/rustup \
  --source-sha 628af18056dfcfc08846f548ce890a5feec5dead \
  --source-tree e72fe556c601249e9b7776d79383e8e9935d44d6 \
  --checker-sha 628af18056dfcfc08846f548ce890a5feec5dead \
  --mode final --qualification-authorized
```

Ожидание: exit 0, 15 matched steps, 28 Rust-тестов, 12/12 прежних проб, source_files_changed пуст. Внутреннее имя статуса `S5_R1_ENGINEERING_CHECKS_COMPLETE` сохранено без редактирования runner; факт собственного исполнения аудитором и вердикт находятся в отдельных аудиторских файлах.

## 2. Независимые семантические пробы

```bash
python3 docs/auditor/DEV-01-REAUDIT-2026-11-29-R1/evidence/semantic/run_semantic_checks.py \
  --source /workspace/scratch/ecc0f6923fae/reaudit-clean/source \
  --target /workspace/scratch/ecc0f6923fae/reaudit-clean/target \
  --toolchain /workspace/scratch/ecc0f6923fae/audit-toolchain \
  --output /workspace/scratch/ecc0f6923fae/auditor-semantic
```

Ожидание: exit 0, 170/170. Скрипт использует соседний probe.rs, связывает его с неизменённым release rlib, записывает полные синтетические входы/ответы. Нового Cargo member нет. Это отдельные проверки конкретных рисков изменённого parser/type/origin, не расширенный production scope.

## 3. Source → delivery и доказательства

```bash
python3 docs/auditor/DEV-01-REAUDIT-2026-11-29-R1/evidence/verify_integrity.py \
  --repo /workspace/scratch/ecc0f6923fae/genezis-audit \
  --replay /workspace/scratch/ecc0f6923fae/reaudit-clean \
  --toolchain /workspace/scratch/ecc0f6923fae/audit-toolchain \
  --output /workspace/scratch/ecc0f6923fae/audit-integrity-new.json
```

Проверяются 1958 входов и mode/blob, 32 разрешённых отчётных добавления D′, 44 инженерных журнала и 30 журналов собственного replay, 21 crate archive, объявленные MSRV и замена одного ошибочного старого теста. Frozen D2 subtree сверяется с независимо полученным через GitHub идентификатором `edc8f929ceea476e7a3a269e6417b69d10247f5f`. При желании повторно получить этот идентификатор: GitHub Git Trees API для принятого D2 `5d1c3262e936c5a2bb3f8cdb1743cee099103842`, путь `docs/d2/v2`.

Интеграция S1–S5 проверена отдельно через GitHub recursive trees на commit из evidence/component_integration.json. Сравниваются path/mode/type/blob; четыре перечисленных там report-only файла прочитаны по закреплённым ссылкам и не объявляются скопированными в X′.

## Область вмешательства

Production source X′ и D′ не редактировались. Инструменты/синтетические входы аудитора и binaries создавались вне source. Публикация добавляет этот каталог к D′. Ни новый отчёт, ни его MANIFEST не являются поводом повторять полную сборку: потреблённые входы проверяются по точным SHA. Main и accepted D2 не меняются.

Raw stdout/stderr сохранены побайтово. В workspace_tests.stdout.txt присутствует фактическая завершающая пустая строка cargo test; её не удаляют ради `git diff --check`. При проверке оформления исключается только этот конкретный raw-log путь, его целостность проверяется SHA-256.
