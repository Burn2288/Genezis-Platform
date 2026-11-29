# OP-RECOVERY-01 · cold-only peer review

Reviewer Stream1 лично. Source S4b32429d07bd99ed9bd5a1184bd885f2258651f5c. Healthy OP-entry не пересматривался. Прочитаны COLD_RESTORE/STORAGE/INVENTORY/PORTS/schema и ссылки OP/build/operations. No new agents, runtimeNONE.

## Предметные доказательства

| Predicate | Норма и documentary trace | Исход |
| --- | --- | --- |
| Полностью потеряна primary DB | RecoveryBootstrapTrust digest установлен OP_ROOT_PROVISIONER, fixed custody descriptor/TLS до profile; policy/profile подписаны двумя current root authorities; controller не читает primary/config как authority. External_cold records и provider/trust surviving. | CLOSED_DOCUMENTARY |
| Два независимых authorizer | Case requester и другой current eligible subject получают свежие FIDO2 proofs на один target/control_version/next_fence. cold.lease.issue consume обоих в custody TX; никакой OpSession/JIT не нужен. Actual independence — deployment evidence. | CLOSED_DOCUMENTARY |
| Target/backup/release binding | Signed RecoveryBackupManifest+chunk index+fixed target slot/release compatibility входят immutable RecoveryTarget digest. Host fences old writer до restore. Client не задаёт SQL/path/role; stale/unverified backup не получает RPO claim. | CLOSED_DOCUMENTARY |
| Target commit и потеря внешнего ответа | Step PREPARED в custody до I/O; target marker commit вместе с SQL. External commit проверяет signed host result и rereads exact marker. Exact marker→original receipt без SQL; proven rollback→новый ticket; ambiguous→UNKNOWN isolated/fenced. | CLOSED_DOCUMENTARY |
| Lease expiry/restart | Ticket<=60s, lease900s, no new work после expiry. Already admitted isolated unit имеет явно bounded revocation race; отсутствие instant distributed cancellation признано. Неизвестный результат не switch/ready. Fresh two-person lease на same case с новым fence/generation, current proof tuples и read-only unresolved reconciliation. | CLOSED_DOCUMENTARY |
| Privacy/generation/reopening | APPLY_CURRENT_BARRIERS exact current head/key/privacy required consumers+ACK/OP invalidation/UNKNOWN evidence; FINALIZE→REOPEN_PENDING, generation advances, target reapplies at final generation. ready.ack CAS current lease/fence/evidence→NORMAL/COMPLETED. Expired lease требует fresh approval, product effects остаютсяfalse. | CLOSED_DOCUMENTARY |

Source [COLD_RESTORE](https://github.com/Burn2288/Genezis-Platform/blob/b32429d07bd99ed9bd5a1184bd885f2258651f5c/docs/d2/v2/COLD_RESTORE.md) §§Authority/Fixed protocol/Lease fences/Privacy barriers/Exact verification inputs/Closed continuity; [DDL](https://github.com/Burn2288/Genezis-Platform/blob/b32429d07bd99ed9bd5a1184bd885f2258651f5c/docs/d2/v2/COLD_RESTORE_STORAGE.md); [18 fixed ports](https://github.com/Burn2288/Genezis-Platform/blob/b32429d07bd99ed9bd5a1184bd885f2258651f5c/docs/d2/v2/COLD_RESTORE_PORTS.json). Schema/ref existence и finite predicates подтверждены опубликованным checker, а не runtime.

## Воспроизведённые проверки

Python3/jsonschema: published check_cold_restore.py выполнен как documentary-only checker после чтения кода.63definitions/63instances,29lifecycle shapes,17bound trace records,22execution negatives,7lease negatives,5readiness negatives,18ports,16inventory records,49local refs. Missing-primary positive/lostACK/UNKNOWN/RPO-RTO models прошли. Это ограниченные конечные модели и структурная проверка; crypto/SQL/host-fencing/provider/runtime NOT_RUN, независимый PASS всего проекта не присваивается.

## Source disposition и остаток

OP-RECOVERY-01 из a02373d теперь CLOSED_DOCUMENTARY по указанному witness при surviving independent custody/provider/trusted host/verified backup. Потеря самой independent authority — отдельно определённый safe refusal до доказанного восстановления current authority, не silent product-snapshot restore. Никакого bypass/new tenant privilege не внесено.

Канонический S3 на момент проверки всё ещё74aee17e8eced4898561bb8f051833d5085cc028, OP/resource/source cases ещё лично интегрируются. Final combined architecture/schema/port review PENDING_PUBLISHED_S3.105accepted scope сохранён. Текущий checkpoint не означает общую готовность.
