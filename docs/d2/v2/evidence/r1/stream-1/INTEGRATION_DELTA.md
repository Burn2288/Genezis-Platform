# Предметная передача S2/S4

Адресный review от Stream 1 до финального интеграционного SHA.

| Получатель | Обязательная синхронизация | Конечный документарный контроль |
| --- | --- | --- |
| S2 UX | Support availability использует UTC Mon–Fri [07:00,15:00); отсутствие назначенного дежурного даёт конфигурационную недоступность, не обещание ответа. RTO — accumulated working time. | Fri14:00 incident → Mon10:00 deadline; Fri15:00 CLOSED; Mon07:00 OPEN; locale меняет только отображение. |
| S4 ops | Backup daily00:00UTC, rolling30d, RPO24h; RTO4 working hours, support UTC07–15. Удалить hourly/RPO1h/local10–18 из текущего нормативного слоя. | Incident14:00 с последним snapshot00:00 имеет age14h, проходит RPO24h; потеря >24h не проходит. |
| S4 build | Единственный владелец invocation/config/health/migration contract. Artifact graph S1 описывает producer/consumer, не альтернативные CLI. Реальные адреса/лица/secrets — typed launch inputs. | Чистая будущая сборка backend+MiniApp → migrate → ingress/worker → readiness → rollback с явными output paths. |
| S2/S4 auth | First-factor bootstrap отдельный limited permit; subsequent enrollment и recovery имеют независимые guards; локальная мутация связывает receipt без Telegram Operation. | New identity без factor достигает first active factor по разрешённому пути; обычная session не публикует protected configuration. |

Это переданная точная delta. Принятие редакторами и независимая проверка их артефактов будут закреплены отдельными SHA; текущий документ не утверждает ещё не полученные ответы.
