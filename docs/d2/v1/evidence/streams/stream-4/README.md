# D2 Stream 4 candidate handoff

Дата проверки 2026-11-28 UTC. База f0d28357a1d5912b86778ead93d6ebbc6d172101. Принятый D1 cff2e1bce49084af8aed615217e292dd752ca9ed.

Исполненный scope: D2-S4-01/02/03 — 12_AUTH_PRIVACY.md и CAPABILITY_MATRIX.csv; D2-S4-04 — 13_RULESPEC.md и schemas/rules.schema.json; D2-S4-05/06 — threat/custody/runbooks/build/config/restore в 14_OPERATIONS.md. Статус INITIAL_CANDIDATE_WITH_OWNER_DECISIONS, W3_PENDING. Это конкретный первоначальный срез для синхронизации, формальные общие DTO и transaction layouts согласует Stream 3.

Прочитаны пакет D2, повторный аудит и распоряжения владельца на базовом SHA. Нормативные источники — принятый D1, EX-01…09 и TB-09 в [проверенном ledger](../../../../../d1/v2/evidence/r1/VERIFIED_SOURCE_LEDGER.md). Оригинал ZIP напрямую в этом потоке недоступен; чтение и хеширование оригинала авторами ledger не заявляются собственными проверками Stream 4.

Процессы: /root/auth — завершён; /root/rules — завершён; /root/ops — завершён. Запущены три дочерние задачи, дополнительных детей нет. Первичная редакционная проверка исправила сроки хранения, browser challenge lifecycle, ссылку источника, admission quota transaction и неопределённую корреляцию собственного Telegram update. Последний случай теперь quarantine без нового automation root.

Открытые решения: механизм и provider MFA, первый owner и недоступный независимый approver, регион/оператор/провайдер, retention и правовая допустимость, handle format/cooldown/review, Q-14/Q-16 limits, Q-20 support hours. Конкретные рекомендованные значения в документах PROPOSED. Их наличие не означает owner approval. Материальные OPEN препятствуют финальному 100% полного манифеста.

Сохранены AUTH-01/HANDLE-01/REG-01/RULE-BOUND-01 и семьи CR-01…18; раскрыты собственные child operations. CR-12/13 сохраняются у Stream 3. U/Q/A исходного D1 остаются неизменными в истории. Примеры синтетические. Проверка схемы и документов не является runtime acceptance. Следующая волна сверяет интерфейсы с потоками 1/2/3/5 и общий candidate. После окончательной документарной приёмки действует DOCUMENTATION_FROZEN_WAITING_OWNER_DEVELOPMENT_COMMAND.
