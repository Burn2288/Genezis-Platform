# S1 auth / operational review

Полностью прочитаны AUTH01/02 наb3f1d53e58640ae070975534d27e00540d4675e3, S3 766a6815221946a8b942e68df367a34b4c38bfc7, S4 4d1c1d2983cceeeb9e81a2f368ed8357e4b8e534. Решения S1 связаны с точными chief ADR; новые противоречащие варианты не введены. Все105accepted остаются в scope; manual newcomer/raid не объявляет автоматический detector, требует bounded protection/expiry/resource branches и source parity U06. Runtime NOT_RUN.

| ID | Контрпример / ответ | Статус |
| --- | --- | --- |
| S1-OPS-INSTALL-01 | S4 BUILD_RUN_CONFIG:96 уже добавляет --installer-db-ref file:///installer_db?version=1 для install. Это закрывает отсутствие locator install. Но migrate table явно не требует этот flag; после READY installer role disabled, а дальнейшие upgrade migrations требуют привилегий. S4 должен определить typed maintenance credential ref, credential permission profile/activation lifetime и exact migrate invocation вне runtime digest, включая disable после migration и provenance install trust. Контроль: install→READY→disable installer→serve digest unchanged→upgrade migration с явной новой временной authority. | OPEN_S4 |
| S1-AUTH-01 | Новые owner/invited/recovery пути имеют разные source authority. S1 принимает exact chief predicates и ссылки; схемы invited branch пока в работе. Проверить issuer-source version/epoch revoke до completion, factor created не отменяет обычный accept gate. | ALIGNED_S1_PENDING_S3 |
| S1-OPS-MODULE-01 | Девять operational records распределены между существующими MOD01/03/06/07, config/proof authorization MOD02; product inventory S3 отдельно. Координатор не становится shared writer. | RESOLVED_S1_REQUIRES_S4_CONFIRMATION |
| S1-RETRY-01 | Единый max_attempts5 including initial/hard10/delays[1,5,30,120,600] принят. Старые8/1..300 не являются current; S3 §10 должен их заменить при финальной публикации. | ALIGNED_S1_PENDING_S3 |

Реальные issuer keys/role grants/DB address — typed checked deployment inputs, не примеры существующих credentials. Blank-source installation authority задаётся установленным trust registry/signature/permit и narrow DB permission profile; installation receipt не выдаёт tenant access. Secret refs не возвращаются public APIs. Payload проверен как нормативные документы без ключей/персональных записей. Новых детей нет. Общая готовность не объявлена.
