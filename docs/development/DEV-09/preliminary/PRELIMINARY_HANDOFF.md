# DEV-09: предварительный отчёт и конкретный вопрос Главному аудитору

Статус: **88%, не READY**. Это предметная консультация DEV-09 по прямому
предложению владельца. Комплексный аудит №2, merge и DEV-10 не запрашиваются.
achieved_level=NONE; production_ready=false.

## Что завершено

Registry, dispatcher, обязательный policy path, schema/handler binding и интеграция
с DEV-08 реализованы пятью существующими потоками. Новых AI, субагентов и reviewers
не создавали. Main и frozen DEV-08/D2 сохранены. Точные исходники, ownership,
нормативная матрица и история компонентных проверок входят в Source C2.

Source C2: `184a89c53557f676407c2e6328dbc9571a63876e`,
tree `8cb53d605cdf86bb27a6b9c06df9c9fef33e9981`, ref `dev/dev-09-source-c2`.
Control C2: `c91b277c85c2606f9d9c3035f0b6f8fc70bf79ca`,
tree `9e4d8c8dc843ef73e7dcdcaebe8ebd7ca9e1f6bc`.

## Что произошло в CI

[C2 run 47159649900](https://github.com/Burn2288/Genezis-Platform/actions/runs/47159649900),
job 144443251020: итог **failure**, фаза `postprocess`, `KeyError`.
Все четыре исполняемых шага в сохранённом commands.json имеют exit 0:
DEV08 regression, locked native build, новые module tests, новый native driver.
В сохранённых данных — 43 новых native executions и 57 module pass names.
Это факты исполнения; общий PASS по одному producer exit не присваивается.

PARTIAL artifact `15754262387`:
SHA256 ZIP `4f1157ac8344ed9c55d1cae848ad7658f65702099453b0aaf30f8f073539f892`.
Chief проверил официальный digest, finite allowlist, privacy и все 10 375 payload
хешей. Отсутствуют только REQUIREMENTS_RESULTS, SELF_CHECK и SOURCE_DIFF_VERIFICATION.
Оригинальные RESULT=PARTIAL, execution Source=C2, логи и hashes не изменяются.
Root выполняет отдельную read-only семантическую сверку; она ещё не закончена.

Причина в новом DEV09 reporting code: requirement_rows использует результат
unchanged DEV08 collect.validate как raw RESULT и обращается к ordinary_names /
isolated_name_executions. Старый collector возвращает компактный manifest; actual
проверенные счётчики лежат в regression/RESULT.json. S5 read-only воспроизвёл
KeyError на настоящем C2 corpus и исправляет только новый collector. По текущему
сообщению S5 исправленный verifier построил A–Q с execution_source=C2, R=NOT_RUN;
tamper-пробы и публикация точного code/evidence ещё продолжаются.

Первый C1 run 47149051907 тоже failed, но внутренние результаты тогда не были
выгружены. Его причина остаётся UNKNOWN; данные C2 не приписываются C1.
Официальные C1 факты сохранены в carrier
`123d94baee083f0f9b497c668bde134cb261c006` (ref dev/dev-09-ci-attempt-01).
Диагностический пробел INT05 исправлен до C2 и проверен 21 synthetic utility /
10 metadata negatives. Старые программы, fixtures, ожидания и runtime не менялись.

## Просьба помочь зафиксировать протокол закрытия

Предпочтительный путь Chief: исправить reporting-only collector в отдельном
кандидате, не повторяя продуктовые тела ради отчёта. Сохранить исходные C2 headers
и PARTIAL без переписывания; явно разделить execution Source C2, verifier Source
и финальный candidate Source. Проверить Git-объектами равенство **всех фактически
потреблённых execution inputs** (Rust/Cargo/vendor/schema/fixtures/native driver /
старые программы), разрешив только явно перечисленные reporting/control changes.
Новый read-only controlled run должен проверить retained corpus исправленным
verifier, отрицательные semantic/package controls и применимость к кандидату.
Затем отдельные Delivery/Handoff и фактическое Source→Delivery сравнение закрывают R.

1. Достаточен ли такой протокол предметной приёмки без третьего полного product
   rerun, если input equivalence полная и execution/verifier attribution явная?
2. Какие точные доказательства и ограничения нужны для candidate applicability?
3. Предпочтителен ли отдельный corrected Source + read-only qualification controls,
   либо иной способ сохранить честный exact-source статус без relabelling C2?

Никакого waiver старых checks или замены ожидаемых результатов не запрашиваем.
Если обнаружится реальная delta потреблённых execution inputs / неполное критичное
доказательство, повторять только обоснованно необходимые проверки.

## Что осталось

Принять исправленный verifier и applicability proof; завершить semantic/package
readback на сохранённых данных; создать finite Delivery и фактический R; добавить
финальный Handoff и остановить все пять потоков. Полная инженерная готовность и
независимый PASS пока не заявлены.
