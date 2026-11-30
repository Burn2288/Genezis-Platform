# DEV-06 — критерии инженерной приёмки

| Вес | Критерий | Доказательство |
| --- | --- | --- |
| 10% | Точная база, нормативная сверка, владение и интерфейсы | OWNERSHIP, DECISIONS, API_SEAMS, сравнение Git-объектов |
| 15% | Единый loader, предел 65536, defaults, duplicates, числовая точность и mode assertion | Прежний DEV-01 loader и адресные тесты, независимый config corpus |
| 15% | Типизированная эффективная конфигурация, provenance, классификация 52 полей | EffectiveConfig component и интеграционные проверки |
| 20% | Строгие Secret/Recovery references, FD resolver, 8192, UID10001/0600, TTL60 и отзыв | SecretResolver component, реальные Docker fixtures и ожидание TTL |
| 20% | Immutable snapshot, проверки изменений, атомарная публикация и startup sequence | Snapshot component, недоступные production ports, сквозной release+secrets |
| 20% | Чистая квалификация и применимость X→D | Закреплённый runner, полные прежние регрессии, hashes и Git manifest |

Каждая группа A–N подробно связана с ожидаемыми результатами и доказательствами в REQUIREMENTS_MATRIX.md. Подготовительные результаты сохраняют собственный source и не заменяют финальную квалификацию.
