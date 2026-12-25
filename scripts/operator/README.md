# Нативный клиент OP_AUTH

Запускается отдельно от Mini App, Python 3.11+ и jsonschema 4 с проверкой форматов.
Использует схемы из docs/d2/v2. Нужен отдельный OP-сервис с брокером FIDO2 и проверенным реестром сотрудников.
Изолированный тестовый обработчик DEV-21 для реального входа не подходит.

Команды запускаются из корня репозитория. Подставьте утверждённые адреса из конфигурации развёртывания.
Номера FD условны. Процесс, который запускает клиент, передаёт открытые приватные дескрипторы.
Один вход — один JSON до EOF, один выход — пустой файл 0600 либо приватный канал.
Для повторного чтения откройте дескриптор заново с позиции 0. Не передавайте секреты через аргументы или переменные среды.

```sh
python3 scripts/operator/op_auth.py --op-origin https://op.example.invalid --deployment DEPLOYMENT login begin --provider PROVIDER --provider-origin https://idp.example.invalid --roster ROSTER --out-fd 3
python3 scripts/operator/op_auth.py --op-origin https://op.example.invalid --deployment DEPLOYMENT login complete --init-fd 3 --out-fd 4
python3 scripts/operator/op_auth.py --op-origin https://op.example.invalid --deployment DEPLOYMENT session read --session-fd 4
python3 scripts/operator/op_auth.py --op-origin https://op.example.invalid --deployment DEPLOYMENT proof begin --session-fd 4 --binding-fd 5 --provider PROVIDER --provider-origin https://idp.example.invalid --out-fd 6
python3 scripts/operator/op_auth.py --op-origin https://op.example.invalid --deployment DEPLOYMENT proof complete --session-fd 4 --binding-fd 5 --init-fd 6 --out-fd 7
python3 scripts/operator/op_auth.py --op-origin https://op.example.invalid --deployment DEPLOYMENT session revoke --session-fd 4
```

После каждого begin пройдите FIDO2 по возвращённому адресу провайдера. PENDING допускает повтор login complete до истечения вызова.
ALREADY_ISSUED означает, что повторного секрета не будет. Обе ситуации возвращают код 2.

FD 5 содержит один и тот же ActionBinding из доверенного источника действия. FD 7 получает результат OpProofEstablish.
Сервис должен заново вычислять привязку, проверять независимость принципалов и однократно потреблять proof при мутации.
Эта команда сама не принимает решения и не предоставляет доступа.

Интеграция требует сверки кодировки заголовков с OP-сервисом. D2 определяет схемы и имена заголовков.
Клиент использует base64url без padding от JSON v1 OpSessionHandle или OpInitiatorHandle.
Для отдельного шага STEP_UP второй дескриптор передаётся через X-OP-Initiator.

Локальная проверка с подменой HTTPS-транспорта выполняется командой
`python3 -B scripts/operator/test_op_auth.py`.
