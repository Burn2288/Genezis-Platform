# CE-R1-AUTH-01: единый первичный допуск и сильная аутентификация

Статус: `ACCEPTED_UNDER_OWNER_DELEGATION`. Автор и исполнитель: `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`. Дата: 2026-11-28 UTC. Полномочие: [OWNER_DELEGATION](https://github.com/Burn2288/Genezis-Platform/blob/ea3167e7b4751532341fb3df81c72e1861ae2130/docs/auditor/D2-REVIEW-2026-11-28-R1/OWNER_DELEGATION.md). Источники: D2-D01/P-R1-01, первичные AUTH-01/SEC-03/TB-09 и предметное замечание D2-A01. Владелец делегировал выбор; конкретные значения ниже выбрал инженер.

## Выбор и альтернативы

Для первого владельца выбран подтверждённый номинированный субъект и один независимый уполномоченный reviewer с phishing-resistant assurance. Это два различных verified actor references. Номинацию удостоверяет установленный trusted issuer по versioned registry; клиент не выбирает собственный issuer или reviewer authority. Наличие токена бота и подтверждение в UI не заменяют независимое доказательство контроля.

Вариант единоличного допуска без независимого reviewer отклонён как несовместимый с первичным инвариантом. Дополнительное требование двух reviewers помимо нового владельца для каждого bootstrap не выбрано: оно вводит третьего человека и расходится с согласованным двухсторонним first-owner сценарием. Для **восстановления при потере всех факторов** выбраны два различных независимых уполномоченных reviewer, ни один не является восстанавливаемым субъектом. Этот recovery-путь не подменяет нормальное добавление фактора с действующим proof.

Два разных actor IDs не выдаются за криптографическое доказательство двух физических людей. Реальное назначение независимых лиц, issuer keys и их permissions — проверяемые deployment inputs. Недостаточные или отсутствующие trust inputs закрывают соответствующий допуск; значения людей и ключей в документах не выдумываются.

## Конкретные параметры и состояния

| Объект | Выбранный контракт |
| --- | --- |
| Bootstrap permit | ISSUED/CONSUMED/EXPIRED/REVOKED; срок не более300s от issuance и не позже минимального expiry исходных verified receipts; bound subject/audience/project/nomination/trust revision; одноразовый consume только FIRST_FACTOR enrollment |
| Enrollment и challenge | Enrollment PENDING→VERIFIED/EXPIRED/REVOKED; expiry не более300s. Challenge имеет собственный lifecycle; ISSUED challenge не означает ISSUED enrollment |
| Step-up proof | ACTIVE/BOUND/EXPIRED/REVOKED, не более120s; точный one-intent LOCAL_MUTATION или EXTERNAL_OPERATION binding |
| Independent approval | Не более900s, отдельное доказательство для точного actor/action/scope/intent/version |
| OP JIT | Не более1800s и не дольше текущей case/approval authority; отдельная phishing-resistant identity, обязательный audit |

Первый permit не требует уже существующего proof, но и не выдаёт tenant capabilities, activation или произвольное добавление фактора. Регистрация первого фактора не активирует проект автоматически. Последующая активация проверяет первый ACTIVE factor, fresh proof, независимое control evidence, текущую версию staged проекта, доступные resource/bot permissions и отдельные binding/effect gates.

## Сохраняемая и сетевая замкнутость

Номинация, control review, permit, enrollment, challenge, credential, mutation receipt и epochs должны иметь точный authoritative store или versioned trusted-adapter mapping. Прежние альтернативные table names не становятся неявными записями. Public command, coordinator, internal writer и state transition ID должны буквально соответствовать выбранной схеме S3. Простого слова «координатор» недостаточно для bootstrap activation.

Браузер получает типизированные WebAuthn public options из разрешённого ceremony begin/evaluate и отправляет ограниченный authenticator response в объявленный endpoint/branch. Trusted adapter проверяет challenge, origin, RP ID, signature, user verification, владельца credential, expiry и replay; только после этого создаёт проверенный внутренний receipt. Opaque response_ref без достижимого producer не является пользовательским способом регистрации. Server-owned adapter state имеет versioned codec, bounded protected persistence и restore/expiry policy; приватные ключи не выдаются серверу и не попадают в документы.

## Влияние и проверка

S3 синхронизирует public/internal schemas, DDL, writers, полный автомат и postconditions. S4 переписывает §12 одним текущим слоем и согласует trust/config/adapter inventory. S1 связывает решения и source parity, S2 — достижимый UI/browser flow, S5 независимо проходит zero-factor→enrollment→factor→proof→activation, дополнительные факторы и lost-all recovery. Проверки включают self-review/wrong audience/expired or revoked receipt, одновременный consume, restart, два разных ключа повтора, неподходящий authenticator response и отсутствие скрытых tenant rights.

Обычные strong-assurance и recovery нормы сохраняются. Runtime/live `NOT_RUN`, implementation level `NONE`, начало разработки не разрешено.
