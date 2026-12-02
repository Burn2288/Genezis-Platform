# S4 — перекрёстная отдельная проверка чужих компонентов DEV-01–06

**ENGINEERING_CROSS_REVIEW_COMPLETE · NOT_AUDIT2_VERDICT.** 332/332 новых конечных проб совпали с заранее сформированными ожиданиями; расхождений в этой выборке нет. Это не audit2 PASS и не утверждение отсутствия всех дефектов. Работу выполнил существующий поток S4 лично, без дополнительных ИИ, субагентов или запуска аудитора.

## Неподвижный предмет и применимость

X6 `ec2534650b3b61b9c6fa7c281153ac7987bee980`, tree `c7b66b4970b93c7e907778cf18e05d4d1dd427c1`. Merge subject M `4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d`, tree `6e463651be01d19db030affff3b3eef8b977489a`. M не заменён новым кандидатом. Новые документы/evidence публикуются дочерним коммитом отдельной S4-ветки от M и не меняют его. Все **6871** исходные Git-записи X6 присутствуют в M с теми же path/mode/type/blob.

Из `git archive X6` извлечён новый каталог с изначально отсутствовавшим target. Собраны неизменённые production contracts/runtime; внешний probe связан с их release rlib, без cfg(test), без shim и без замены parser/ожиданий. До/после выполнения сверены SHA256 всех исходных файлов: изменений нет. `CROSS_REVIEW.json` закрепляет exact source/merge trees, 12 основных input hashes, probe/generator/runner/cases hashes, команды и raw log hashes. M и frozen D2/продуктовые файлы не редактировались.

## Матрица авторства и полного scope

| Scope | История авторства S4 | Что засчитывается здесь / пробел |
| --- | --- | --- |
| DEV01 loader | S4 писал исторический loader; S1 — новые DEV06 seam/accessor/assertion. | Наблюдения loader только подтверждающие взаимодействие. Независимая проверка всего собственного loader **не засчитывается**. |
| DEV01/06 contracts PositiveInteger/Ord | S2; S4 потребитель и автор удалённого частного comparer, не автор текущего contracts Ord. | Новая bounded Fraction-оракульная проверка и отдельные compact carry/virtual-tail случаи. Не полная проверка всех contracts. |
| DEV02 authorization/UTC | S4 автор. | Только привязка полного scope, **нет независимого кредита и нового исполнения**. Требуется отдельный reviewer. |
| DEV03 manifest/integrity/composition | S2/S3 — manifest/integrity; S4 — composition. | Весь scope остаётся в общем audit package; динамические пробы manifest/integrity здесь не запускались, composition исключена из независимого зачёта. |
| DEV04 filesystem/wrapper | S3 — adapter; S4 — wrapper. | Новых filesystem/privileged/race-проверок здесь нет. Wrapper собственного авторства не засчитывается. |
| DEV05 installed verifier/context/CLI | S2/S3 — context/adapter; S4 — CLI и private checked-authority/composition. | Installed/custody CLI и собственные компоненты не запускались и не засчитываются. Их review остаётся у иных назначенных проверяющих. |
| DEV06 effective fields/defaults/provenance/refs | S2 — EffectiveConfig; underlying loader имеет смешанную историю. | Новая перекрёстная проверка именно неавторского слоя S2 и его стыка с accepted loader; не переименование инженерного потока в независимого аудитора. |
| DEV06 SecretRef/RecoveryRef grammar | S3. | Новые grammar products и per-field typed dispatch. Нет исполнения secret filesystem, TTL или revoke в этом отчёте. |
| DEV06 snapshot/startup | S4 автор. | **Полностью исключены из независимого зачёта.** Этот probe не вызывает их API или synthetic ports. |

Машиночитаемая детализация и hashes прочитанных существующих тестов: [SCOPE_AND_AUTHORSHIP.json](SCOPE_AND_AUTHORSHIP.json). Таким образом, эта работа не закрывает одна весь DEV01–06 audit2 scope. Для общего покрытия нужны другие cross-reviews, audit1 DEV06 и отдельно оформленное независимое заключение согласно распоряжению владельца; S4 его не присваивает.

## Новые вопросы и оракулы

Перед проектированием проб прочитаны существующие PositiveInteger order tests, EffectiveConfig tests и SecretRef tests на точном X6. Нативная сетка 1..128, одиночный explicit default и уже перечисленные единичные malformed refs повторно как новые результаты не запускались. Добавлены взаимодействия и диапазоны, отсутствующие в просмотренном компонентном наборе; это не утверждение, что ни один похожий вход никогда не встречался во всех исторических evidence.

| Группа | Проб | Ожидание и отличие от прежнего покрытия | Результат |
| --- | ---: | --- | --- |
| numeric_ord | 240 | Seed 606041; коэффициенты 9–69 цифр, scale/exponent варианты. Python Fraction(Decimal(token)) из stdlib даёт точное математическое сравнение без f64; проверяются Ord и согласованность Eq. | 240/240 |
| compact_ord | 9 | Экспоненты длиной 32/127/512 цифр; математически явный перенос 10000eE=1e(E+4), virtual suffix и последний разряд коэффициента. Python вычисляет только E и E±k, никогда 10**E. | 9/9 |
| defaults_provenance | 3 | Одновременная явная материализация всех schema defaults в ingress/worker/all с CLI mode assertion. changed_fields пуст; origin defaults становится File, process_mode — CliAssertion. | 3/3 |
| effective_numeric | 2 | Одновременно три unbounded version-поля: эквивалентная запись выше u64 и коэффициент с 1000 нулями/компенсирующей экспонентой. S2 changed_fields остаётся пуст. | 2/2 |
| dependency_dispatch | 38 | Каждое из 19 configured dependency fields отдельно: 16/17-значная версия, два recovery-поля должны использовать Recovery, остальные Secret. Ожидания исходят из schema field pattern, не из возвращённого product enum. | 38/38 |
| grammar_parity | 40 | Прямое произведение key length 127/128/129, depth 1/2 и version width 16/17 плюс выбранные новые lexical мутации. Python fullmatch frozen pattern + maxLength + нормализованные компоненты согласно BUILD_RUN_CONFIG. | 40/40 |

Форма schema и безопасная разрешимость ссылки различаются: regex recovery допускает `/`, но empty/dot components должны закрываться semantic/ref gate. Эти различия не объявлялись дефектом лишь по одному regex. Проверяются только строковая грамматика и типизированная dispatch, не фактическое разрешение на чтение secret files.

Для новых effective/ref observations дополнительно проверено отсутствие собственных синтетических markers `cross_synthetic` и `/nonexistent/cross` в результатах/диагностике. Реальных секретов, токенов, аккаунтов или пользовательских данных нет; refs/числа/пути специально синтетические. Это не content scanner и не proof всех diagnostic paths.

## Исполнение и воспроизведение

Команды cargo/rustc version, build, compile probe и execute завершились ожидаемым exit 0. Rust/Cargo 1.85.0, `cargo build -p genezis-runtime --release --locked --offline`; новый target находится вне распакованного source. Запущены только 332 собственные пробы, а не полный исторический regression.

```bash
CARGO_HOME=/path/to/cargo RUSTUP_HOME=/path/to/rustup \
  python docs/development/DEV-05-06-CLOSURE/evidence/audit-execution/stream4/run_probes.py \
  --work /absolute/new-empty-work-directory
```

`--work` должен отсутствовать. Все pinned Git-объекты и exact dependencies должны быть доступны локально; network fallback не включён. При недоступной среде фиксировать BLOCKED/NOT_RUN, не подменять ожидания. Генератор и внешний Rust probe приложены, expected/actual лежат в `cases.jsonl` и `execute.stdout.txt`, raw stderr/build/version/compile журналы и их hashes — рядом.

## Вывод и оставшиеся границы

В этой ограниченной перекрёстной проверке новых расхождений с приведёнными D2 ожиданиями не обнаружено; продукт не исправлялся. Полный regression, privileged custody, filesystem TTL/revoke, авторские S4 composition/snapshot/CLI и недостающие области DEV01–06 не считаются выполненными этим отчётом. Никакого audit2 PASS, разрешения main merge, READY или DEV07 не выдано. Формальная независимость аудитора и применимость всех общих результатов к M остаются предметом закрытия Chief/владельца.
