# D2-CORRECTION-R1 — изменения относительно проверенного D2/v1

Статус этой записи: `PAUSED_BY_OWNER_PARTIAL`,2026-11-29. Она описывает выполненные документальные изменения и границы доказательств; не заменяет итоговые findings/gates и независимое заключение. Текущая остановка и остаток зафиксированы в [отчёте аудитору](PAUSE_HANDOFF_2026-11-29.md). Новые работы до отдельной команды владельца не запускаются.

## Основание и история

Проверенный прежний subject: `3564b6bc4273e6098aec05bdac487e7b91ca189b`, tree `1e6d4c841b8b7f0b47e49306750e95a3ba4c6c0f`. Аудиторское основание R1: `ea3167e7b4751532341fb3df81c72e1861ae2130`. Новый нормативный каталог — `docs/d2/v2`; прежний `v1`, D1 и аудиторские пакеты сохранены. Точная mode/kind/blob-проверка промежуточного subject `76376b5812696178c08ac266d54bc546f69bbe7d` сохранила все580 baseline entries; итоговый subject будет проверен отдельно.

Оригинальный ZIP и дополнение сверены по закреплённым SHA256;211 извлечённых архивных файлов сверены с ZIP. [Source recheck](evidence/chief/SOURCE_RECHECK.md) честно различает проверку байтов и предметное перечитывание. Исторический Core не объявлен восстановленным; принята документарная [Core strategy](decisions/CORE-STRATEGY.md).

## Документальные решения

Индивидуальные Q/P-R1/D2-D и дополнительные CE-R1 решения оформлены с выбранными значениями, источниками и последствиями. Автор конкретных рекомендованных выборов — `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`; это не личное утверждение владельцем каждого параметра. Отдельно закреплены [compute reservation](decisions/CE-R1-EVAL-01.md), [first owner/recovery](decisions/CE-R1-AUTH-01.md), [invited first factor](decisions/CE-R1-AUTH-02.md) и [custody intake](decisions/CE-R1-CUSTODY-01.md).

Операционный профиль: daily00:00 UTC, encrypted rolling30d, target RPO24 elapsed hours, target RTO4 accumulated working hours Mon–Fri07:00–15:00 UTC. Непригодная копия или превышение цели остаются нарушением; наличие расписания не доказывает RPO. Реальные люди, провайдеры, адреса и credentials остаются типизированными проверяемыми deployment inputs.

## Контракты и данные

Существенно расширены полные public/internal DTO, authoritative fields, typed writers/producer ports, автоматы, events и result/state bindings. Внесены явные first-owner activation и invited first-factor пути, local-only proof/receipt semantics, tenant/global privacy и RESTORE completion, null-safe consumer dedup и сериализация semantic replay key. Для evaluator выбран reserve-before-compute с durable outcomes и whole-plan action/event commit. Stateful moderation задаёт sliding receive-time window, отдельные message/delivery identities и rolling notification suppression. Initial-space policy и migration имеют сохранённые revisions/cohorts/progress/restart semantics.

First-resource/R2 admission и14 дополнительных source cases личной квалификации S5 опубликованы S3 `d8cd637367ebb8db611f03a4d026ace0c518b357` и интегрированы chief `ba41de7`. Полный результат S5 `5acf723` содержит105 личных notes и315 критериев, включая дополнительные concrete gaps сверх14 central cases. Их current-source disposition, cold-genesis canonical join, синхронизация UX и peer readback продолжаются; общая готовность не установлена.

## OP, custody и эксплуатация

[BYOB custody](BYOB_CUSTODY.md) и [OP security](OP_SECURITY.md) отделяют secret intake, independent authority, обычный OP login/proof/JIT и tenant privileges. Healthy-primary OP-entry прошёл личный peer review S1 на exact S4 `cd4096ba08bf4c8bb325a7682feb438eb55160f8`.

[Cold recovery](COLD_RESTORE.md) S4 `b32429d07bd99ed9bd5a1184bd885f2258651f5c` закрывает зависимость авторизации восстановления от потерянной primary DB в явно выбранном случае surviving custody/provider/host/backup. Введены typed external records, fixed private ports, two-person FIDO2 leases, bounded tickets, durable unknown/readback, old-host fence и current-generation/privacy/consumer readiness. S1 опубликовал отдельную [cold peer-рецензию](evidence/r1/stream-1/COLD_RECOVERY_PEER_REVIEW.md). Chief воспроизвёл конечные shape/model checks; SQL, криптография и disaster drill не запускались.

Chief `2a5d004` исправил39 `length(timestamptz)` в OP design DDL на finite timestamp checks, сохранив wire string bounds и nullability. Это адресная документальная коррекция, не заявление о выполнении SQL.

## Приёмка, организация и границы

Матрица трёх будущих уровней сохраняет `achieved_level=NONE`; первый будущий общий рубеж — FUNCTIONAL_TEST. S5 лично квалифицирует все105 принятых функций, конечные критерии и clean-room routes; counts/shape-validity не заменяют смысловую достижимость всей цепочки.

Позднее распоряжение владельца `8f8a08cf593b5a858bf1b907b5c8930bc57c5a71` заменило прежнюю многоуровневую организацию: только пять существующих самостоятельных потоков, без новых/возобновлённых субагентов. Прежние30 requirements/work-package rows сохраняются как scope/history, не число обязательных автономных задач. Исторические дочерние контексты учитываются отдельно; idle metadata не присваивает им содержательную приёмку.

Разработка, runtime/live, deployment, расходы и merge main не открыты. После полной независимой приёмки документации — `DOCUMENTATION_FROZEN_WAITING_OWNER_DEVELOPMENT_COMMAND`. Итоговый согласованный candidate и exact commit/tree будут переданы один раз после завершения назначенных работ и общей проверки.


D2-RESUME-01 integration: reviewed S3 endpoints and exact common preview443334a integrated; S1 addressed storage8a94278 incorporated. Canonical INDEX/INTEGRATION_REVIEW current pause wording replaced by explicit resume authority; historical pause evidence preserved. Root manifest raw Git check onfa09dda:1063 payloads,580 historical entries unchanged,0 byte/path/history failures. This is not whole-graph semantic qualification or final completion.


## D2-RESUME-01 — согласованный нормативный остаток

Сохранены исходные211 archive payloads и supplement provenance,24 WIP/295 ancestor dispositions,105journeys/59gaps,15original routes/19later traces. Добавлены independent Telegram first-control source/receipt/UOW; private OP_CASE readers и реальные Approval transitions; canonical genesis/postcold; current Session/cookie/restore, Campaign storage, native config/release switch. Исходные39 timestamp/5nullable numeric/2calls_writer/2SECRET policies и CE26/27/28 сохранены. Исправлены фактические issuer/TTL/clock/LOGIN/causality counterexamples и duplicate result bindings; schemas/expected outcomes не ослаблялись. S1/S2/S4 final readback опубликованы; S3 final peer acceptance и S5 common qualification отражаются в едином итоговом handoff. Все12 DOC evidence areas сохраняют веса; новый процент/independent PASS не назначен. Проверяемые input scripts/helpers/dependency closure фиксируются до final source; only12 explicit unconsumed reports допускают source→delivery без полной повторной регрессии при доказанной неизменности входов.
