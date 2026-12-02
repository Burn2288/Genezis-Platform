# Повторная проверка исходной базы главным инженером

Дата: 2026-11-28 UTC. [Машинный результат](SOURCE_RECHECK.json). Проверка относится к документации и происхождению. Она не подтверждает существование исполняемого исторического Core.

Проверены оригинальные ZIP640819bytes и дополнение22608bytes по SHA256 из независимого аудита. Все211 извлечённых файлов совпали с соответствующими оригинальными ZIP payloads; пропусков и отличий нет. Это полная побайтовая сверка инвентаря, не заявление о новом полном смысловом чтении211 файлов. Предыдущее распределённое чтение D1 сохраняет свой статус отчёта исполнителей и собственную историю.

Главный инженер в текущем проходе непосредственно перечитал полное дополнение и следующие первичные документы из проверенного извлечения. Исторические statements рассматриваются с поздними явными owner decisions; ранние pending не возвращаются в действующую норму.

| Первичный путь относительно корня handoff | Применение при коррекции |
| --- | --- |
| `90_HISTORICAL_DOCS_FROM_GIT/source/GENESIS_G0_OWNER_RESOLUTION_2026-10-14.md` | O-01…05: BYOB, точная область3000RUB, daytime, tickets, optional profile, no live/development approval |
| `05_SOURCE_DOCUMENTS/OWNER_CORE_FIRST_DIRECTION_2026-10-17.md` | Core прежде реализации Mini App; исходный порядок сохранён |
| `03_ARCHITECTURE/CORE_ARCHITECTURE_GUIDE.md` | Исторические crate boundaries не повышаются до доказательства durable runtime; target определяется независимо |
| `90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/PRODUCT_SCOPE_V1.md` | Состав функций, общие SIMPLE/ADVANCED, strong admin assurance и browser fallback; позднее O-05 заменяет ранний ticket candidate |
| `90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/TENANCY_AND_AUTHORIZATION.md` | Deny default, server context, tenant keys, scoped capabilities, protected mutations/worker rechecks |
| `90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/SECURITY_BASELINE.md` | Strong MFA/JIT, redacted durable audit, bounded automation, custody, restore guards; бюджет не отменяет controls |
| `90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/IDENTITY_DELTA_CONTRACTS.md` | Operational identity, tenant alias и optional profile раздельны; global handle claim, purpose/retention/reissue/restore |
| `90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/OPERATIONS_AND_DR.md` | Daytime recovery-work и elapsed outage различаются; пригодная копия и journals обязательны; исторические параметры заменены явно принятой ревизией |
| `90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/OPERATING_MODEL_AND_COST_ENVELOPE.md` | LEAN_START, отсутствие вымышленного круглосуточного responder, разделение infrastructure/labour/legal, запрет ослаблять controls ради цены |

Точные первичные file hashes и проверенные нормативные выдержки сохранены в [SOURCE_REGISTER](../../SOURCE_REGISTER.md) и закреплённом [реестре D1-R1](https://github.com/Burn2288/Genezis-Platform/blob/cff2e1bce49084af8aed615217e292dd752ca9ed/docs/d1/v2/evidence/r1/VERIFIED_SOURCE_LEDGER.md). Полный приватный архив и локальные служебные данные не публикуются. Редакторы облачных потоков отдельно указывают, какие оригиналы были доступны именно им; чтение производного реестра не называется непосредственным чтением ZIP.

## Воспроизведение исходного аудита

[BASELINE_REPRODUCTION.json](BASELINE_REPRODUCTION.json) получен исходным прочитанным `checks/check_snapshot.py` аудиторского пакета на точных Git blobs subject3564b6b. Windows worktree/архивирование с CRLF нельзя использовать для сравнения blob hashes; окончательный snapshot создан через `git cat-file --batch`. Все388 файлов и387 payload hashes совпали. Проверены3599 finite field cases с календарным checker и72positive/72negative внутренних instances; mismatches0. Два оригинальных engineer validators также воспроизведены.

Оригинальный checker ищет вложения в своём условном `upload/`, поэтому его поле inputs содержит NOT_AVAILABLE_FOR_THIS_REPRODUCTION. Оригиналы отдельно непосредственно сверены главным инженером и отражены в SOURCE_RECHECK.json. Успех исходных schema cases не закрывает семантические замечания: исходные auth/schema counterexamples воспроизведены и требуют исправленных poststates в v2.

Независимый аудит D2-R1 содержит23 файла,22 manifest payloads. Главный инженер проверил exact file set, bytes/SHA256/Git blob SHA и сохранность всех557 файлов subject. Эти результаты подтверждают происхождение; итоговое исправленное состояние проверяется отдельно.
