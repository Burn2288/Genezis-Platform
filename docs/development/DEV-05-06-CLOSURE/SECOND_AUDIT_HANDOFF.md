# Передача полного DEV-01–06 второму независимому аудитору

**PREPARED · AUDIT2_OWNER_APPOINTMENT_REQUIRED.** Это handoff инженера, не независимый вердикт. Второй аудитор не назначен этим документом и не запускался. Владельцу требуется отдельно идентифицировать аудитора и подтвердить его независимость от пяти инженерных потоков и первого аудита. Если такой аудитор недоступен, пакет сохраняется готовым, а GATE-04 остаётся BLOCKED. Не создавать дополнительную облачную/ИИ-сессию для обхода организационного запрета.

## Предмет передачи

Репозиторий Burn2288/Genezis-Platform. Предварительный предмет — D6 `88bbec838000f2a39eebfb95d84ad554b3348327`, tree `2933bf22ee78f572cae42579d263d5e9de3740a7`, содержащий квалифицированный X6 `ec2534650b3b61b9c6fa7c281153ac7987bee980`, tree `c7b66b4970b93c7e907778cf18e05d4d1dd427c1`.

Полный назначенный scope — DEV-01–06 и их композиция, включая исправленные варианты каждого пакета. [AUDIT_SCOPE_MATRIX.md](AUDIT_SCOPE_MATRIX.md) задаёт отдельный предмет, нормативные входы, audit1 и коррекции; [SCOPE_LEDGER.json](evidence/audit-scope/SCOPE_LEDGER.json) содержит exact source/delivery trees, source→delivery identity checks и изменения product paths к D6. Принятые ранее пакеты не переименовываются и не сокращаются до одной DEV-06 дельты. Вместе с тем аудит не требует выдумывать реализацию будущих компонентов полного Core.

Окончательный merge-кандидат **M commit/tree — UNASSIGNED в этом срезе**. Chief/S1/S5 должны передать его отдельной неизменяемой парой, ссылкой на Draft PR, exact main base, итоговым diff/allowlist и реестром хешей evidence до audit2. Ни имя ветки, ни этот handoff не заменяют SHA кандидата. Собственный будущий SHA документов не встраивается рекурсивно.

## Обязательный комплект для аудитора

1. Полный closure ENGINEER_PROMPT.txt/OWNERSHIP.md от Chief и [матрица scope](AUDIT_SCOPE_MATRIX.md). Source этого задания зафиксирован в commit `6c257199d94579d6225edcff8bf3d3b3915833ec`; после обновления учитывать точный интегрированный документ и его applicability.
2. Все exact X/D из ledger, D6, новый M, main base и неизменный frozen D2 subtree `edc8f929ceea476e7a3a269e6417b69d10247f5f`. Открыть полные trees и проверить payload/metadata, не ограничиваться compare summary или сообщениями инженера.
3. Frozen BUILD_RUN_CONFIG, RELEASE_TRUST, schemas, architecture/contracts/data/storage/acceptance и implementation-level criteria. Ledger содержит blob/SHA256 12 основных нормативных файлов; ссылки на остальные нормы и полный scope находятся в промптах DEV-пакетов и D2 INDEX.
4. Исторические audit1 reports, исходные findings и окончательные re-audits. DEV-01–05 имеют PASS только в своих exact scopes. DEV-05 окончательный статус находится в FINAL_AUDITOR_VERDICT.md, а не в сохранённом preliminary RESULT. Для DEV-06 предъявить фактический подписанный/атрибутированный аудитору PASS_FOR_DEV_06_SCOPE; на D6 его ещё нет. Новое заключение не оформляет инженер.
5. Source-pinned qualification runners и все fixtures/material/canonical payloads; Cargo.lock/manifests/toolchain, хеши входов, ожидаемые и фактические exits, полные stdout/stderr/trace и test inventory. DEV-06 source runner — `docs/development/DEV-06/evidence/run_checks.py`; legacy/corrections runners лежат в соответствующих `docs/development/DEV-0N/**/evidence/`. Проверять фактические пути в exact source, не подменять входы из текущей ветки.
6. Независимые CI DEV-03/04 и DEV-05/R1, их workflow SHA, job logs/artifacts и заключения первого аудитора. Ссылки и границы metadata-наблюдений S4 — в матрице/CI_OBSERVATIONS. Для DEV-06 — подготовленный S2 closure workflow, который первый аудитор сам проверяет/утверждает/запускает; инженерские сценарии не выдаются за новый независимый replay.
7. S1 Git-integrity/ancestry/composition, S3 адресные contract controls, S5 final evidence hashes/applicability и Draft PR от Chief. Не считать незаполненные будущие ссылки выполненными условиями.

## Независимая проверка и воспроизведение

Аудитор после назначения сам определяет достаточный независимый способ проверки и выносит собственный результат. Предоставить ему Linux x86_64 GNU/glibc>=2.35, Rust/Cargo 1.85.0, exact locked dependencies и чистый target. Реальные installed CLI custody-проверки требуют изолированной привилегированной среды с root-owned context, read-only mounted external registry и kernel openat2/procfs. Secret Resolver использует собственные synthetic файлы с нормативными UID/mode. Проверить capabilities до запуска; недоступность среды фиксировать BLOCKED/NOT_RUN, не заменять положительный CLI тестовым harness или production override.

Минимальная проверяемая программа соответствует исходному полному closure prompt:

- Clean locked release build и workspace tests с сохранённым inventory: 209 ранее принятых Rust + 45 новых обычных DEV06; три изолированных теста, пять startup-сценариев и 35 критериев A–N. Эти числа — заявленные критерии/инженерная поставка, их требуется самостоятельно подтвердить, а не принять за собственный результат аудитора.
- 89 CLI DEV05, 9 исходных аудиторских CLI-проб, 31 дополнительный контроль; 66/35/151/12/86/106 регрессии и 49 directory cases DEV04/R1. При изменённом нормативном интерфейсе требовать обоснованное эквивалентное покрытие, не правку ожиданий ради зелёного результата.
- Code review и независимые отрицательные/граничные пробы по каждому scope: JSON object/duplicates/числа; exact integer/UTC/fraction/leap; подпись/scopes/revocation/final expiry; layout/descriptor/mutation/custody; typed refs/TTL60/epoch revoke; snapshot preservation/atomicity/version/classification; startup ordering и unavailable CAS/audit/dependencies; отсутствие raw secret data в ошибках, Debug и доказательствах.
- Проверка актуальных product inputs M. Например DEV06 изменяет loader и добавляет PositiveInteger Ord; DEV05 изменяет private checked-authority representation и descriptor alias checks прежних verifier. Старый PASS не покрывает изменённые байты автоматически. Ledger даёт список дельт, но не заменяет review полной текущей реализации.
- Сверить X→D и применимость результатов при переходе к M: path/mode/type/blob для кода, tests/checkers/fixtures, manifests/lock/toolchain и все потреблённые inputs. Добавление только отчётных файлов само по себе не требует бесконечного full replay, но любое изменение входа требует затронутых повторных проверок и актуализации verdict applicability.

## Как должен оформляться фактический audit2

Только назначенный второй аудитор публикует отдельно атрибутированное заключение: собственная идентичность/роль, независимость, exact M commit/tree, scope DEV01–06, использованные нормы и inputs, методы и ограничения, собственные команды/exits/log/artifact hashes, findings с тяжестью/воспроизведением, конечный вердикт и применимость к M. Повторный запуск тем же первым аудитором остаётся audit1 и не удовлетворяет audit2. S5 engineering qualification и review S4 также не являются audit2.

`SECOND_AUDIT_VERDICT.md` до такого фактического результата **не создавать**, включая placeholder с условным PASS. Настоящий документ им не является. Нельзя закрыть audit2 на основании одних «100%» инженерного выполнения или зелёного Actions status.

## Удерживаемые gates и границы

На срезе D6: audit1 DEV01–05=PASS, audit1 DEV06=PENDING, audit2=UNASSIGNED, M=UNASSIGNED, exact owner merge authorization=NOT_OBTAINED, merge=NOT_RUN, achieved_level=NONE. Это организационные ограничения, а не автоматически новые дефекты кода. Для продвижения нужны GATE-03/04/05, затем отдельное разрешение владельца на конкретный принятый M (GATE-06). Только после этого Chief/назначенный редактор может выполнить контролируемый merge и подтвердить новый main/tree (GATE-07).

S4 не изменяет main, продуктовый код или frozen D2, не создаёт PR/merge от имени Chief и не запускает аудитора. Подготовка пакета не разрешает deployment, SQL, live внешние системы, настоящий startup/READY или DEV07. Если назначения audit2 нет, передать этот готовый пакет владельцу и остановить соответствующий gate с блокером AUDIT2_OWNER_APPOINTMENT_REQUIRED.
