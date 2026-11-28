# Семантическая карта трассировки R1

[Матрица R1](../../../REQUIREMENTS_TRACEABILITY.csv) · [Критерии R1](../../../14_ROADMAP_AND_ACCEPTANCE.md) · [Проверенные выдержки EX-01…09 на SHA аудита](https://github.com/Burn2288/Genezis-Platform/blob/3516eb4c6c9bd5ae500489d87fc3ab6a779dc6fd/docs/auditor/D1-REVIEW-2026-11-27-R1/BASELINE_EXCERPTS.md)

## Цепочки R1

| Норма и источник | Domain и проверяемая грань состояния | UX и capability | Контракт и рубеж |
| --- | --- | --- | --- |
| AUTH-01 = SEC-03, EX-01…03; EX-05 подтверждает сохранение strong auth | StepUpProof создаётся сервером, ограничен actor/session epoch, scope и назначением. Для защищённого эффекта проверяется текущая действительность, истечение и отзыв. OP-identity отдельна, JIT и dual approval применяются в исходной области | UX-ADMIN-STEP-UP — запрос свежего proof или проверенный browser fallback; AssuranceEvaluateScoped — серверная проверка assurance для конкретного действия поверх действующего права | CR-14 Evaluate/establish StepUpProof; CR-09 или CR-12 для соответствующего действия, status/reconciliation из CR-10. A-55/60, C до Mini App и повтор в R |
| HANDLE-01 = O-05/G-ID, EX-04…06 | Profile: private, publish, unpublish и delete; HandleReservation: атомарный claim, release и допустимый reissue. Authoritative uniqueness в одной primary-region registry | UX-PROFILE-OPTIONAL — собственные настройки профиля, выбор публикации и handle. ProfileManageOwn и HandleManageOwn — scoped действия для собственного профиля/резервации из подтверждённой сессии; доступность даёт только общий ответ | CR-15 Profile create/read/update/publish/unpublish/delete, CR-16 Handle availability/claim/release; A-33/56/57, обязательный V1 после принятия C |
| REG-01 = Core Registry, EX-07 | Пара command ID/version задаёт единственную регистрацию. Unknown/unsupported/conflict отличаются от запрета доступа. Context создаётся сервером до handler | CORE-REGISTRY-SYNTHETIC — инженерный путь проверки расширяемости; RegistryDispatchScoped — допуск к dispatch через общий policy path, без самостоятельной authority handler | CR-17 Command Registry registration/dispatch; A-58, обязательный gate C |
| RULE-BOUND-01 = MOD-05/SEC-06, EX-08/09 | RuleSpec и версия проходят bounded validation и evaluate. Отказ публикации и прерванная оценка раздельны; прерывание не выдаёт частичные действия; опубликованная версия сохраняется в аудите | UX-RULE-BOUNDED — ограниченный результат preview/publish и причина остановки с доступным средством отключения по роли. RuleEvaluateBounded — разрешённое оценивание с обязательными пределами в preview/runtime; publish grant отдельный | CR-09 PublishModerationPolicy + CR-18 Bounded rule evaluate; A-59, Core и R |

Названия состояний выше описывают наблюдаемые переходы, а точные enum и коды ошибок сверяются с итоговыми §08–11. UI и матрицы полномочий — интеграционные ссылки на поставки потоков 2 и 4. Названия CR-14…18 согласованы для этой волны; определения в коде и live-пруфы в область R1 не входят.

## Актуальные ссылки из CSV

- CR-12 — ManageCapabilityGrant и CapabilityGrantChanged. Назначение, адресное принятие и отзыв служебных прав относятся к CR-12. CR-08 ChangeGrant / GrantChanged сохранён для AccessGrant участника.
- CR-13 — CorrectOrDeleteSubmission. Исправление/удаление анкеты связывается с CR-13; более широкий запрос коррекции, privacy и restore — отдельные проектные границы, которые проверяются A-30 и A-36.
- ChangeProfile заменён CR-15/16. Historic A-33 сохранён; A-56/57 добавляют атомарность и полный lifecycle.
- Канонические 01–15 в `document_section` — пути относительно интегрированного `docs/d1/v2/`. Для файлов, принадлежащих другим потокам, ссылки в этом срезе разрешаются на [исходном дереве v1](https://github.com/Burn2288/Genezis-Platform/tree/a462bcad92f551538bb86642a6b3d879ca7cd730/docs/d1/v1). Обновлённые определения сверены на закреплённых SHA потоков 1–4 в W3 review.
- [CR-01…13](https://github.com/Burn2288/Genezis-Platform/blob/a462bcad92f551538bb86642a6b3d879ca7cd730/docs/d1/v1/08_CORE_AND_API_CONTRACTS.md), [UX потока 2](https://github.com/Burn2288/Genezis-Platform/blob/a462bcad92f551538bb86642a6b3d879ca7cd730/docs/d1/v1/06_MINI_APP_SPEC.md) и [матрица полномочий](https://github.com/Burn2288/Genezis-Platform/blob/a462bcad92f551538bb86642a6b3d879ca7cd730/docs/d1/v1/10_IDENTITY_AND_PERMISSIONS.md) служат точками сверки унаследованных имён.

[SEMANTIC_INDEX.csv](SEMANTIC_INDEX.csv) показывает для каждой записи её источник смысла, происхождение UX, наличие контрактов и статус унаследованных меток. Унаследованная проектная метка привязана к конкретному требованию и критерию в строке; это кандидат в интеграционный словарь, а не подтверждение отдельного API или выданного полномочия. Редакционная сверка выполнена по закреплённым срезам. Интеграция применяет определения и открытые ответы из W3 review.

## Четыре сквозных разбора

1. Сессия и capability администратора проходят обычную проверку, но CR-14 не подтверждает действующий proof. Команда блокируется до публикации и до постановки эффекта. При новом proof повторяется проверка текущего scope. Для уже принятой команды A-60 отличает истёкший proof до отправки и возможный предыдущий внешний эффект.
2. Два ввода из разных tenant дают один нормализованный ключ. Только одна транзакция CR-16 получает reservation, второму клиенту виден общий конфликт. Повтор победителя возвращает свой прежний результат. Публичный ответ не раскрывает владельца, профиль или membership.
3. Синтетическая команда регистрируется как ещё одна пара ID/version; общий dispatcher не меняется. Dispatch с недостаточным scope завершается до handler; при отзыве после admission повторная проверка перед отправкой сохраняет нулевой внешний эффект.
4. Дорогой разрешённый предикат или превышающий лимит вход останавливает bounded evaluation. Цепочка, превысившая предел порождения или глубины, не создаёт следующего эффекта. Отказ наблюдаем через redacted audit; обе формы интерфейса и preview проходят те же ограничения.

По итогам кросс-рецензии полная разрешимость меток в трёх столбцах CSV фиксируется в [ALIAS_RESOLUTION.csv](ALIAS_RESOLUTION.csv). Редакционные расхождения и ответы перечислены в [W3 review](W3_CROSS_REVIEW.md).
