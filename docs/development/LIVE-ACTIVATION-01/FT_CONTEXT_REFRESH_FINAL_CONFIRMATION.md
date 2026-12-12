# FT-CONTEXT-REFRESH-FINAL-CONFIRMATION · 12.12.2026

**READY_FOR_CONTINUOUS_FUNCTIONAL_TEST_DEPLOYMENT** · 1/1 · FUNCTIONAL_TEST ONLY

[GitHub Actions 49021620701](https://github.com/Burn2288/Genezis-Platform/actions/runs/49021620701) · [FT_PROVISIONING.json](https://github.com/Burn2288/Genezis-Platform/actions/runs/49021620701/artifacts/16637646068) · [Изолированный комплект](https://github.com/Burn2288/Genezis-Platform/actions/runs/49021620701/artifacts/16637112338) · [Бинарники](https://github.com/Burn2288/Genezis-Platform/actions/runs/49021620701/artifacts/16637646079)

Exact Tested Source 9c8a255c735585c189d4aaf8ba7b633ad267d7bf
Tree d270a9cc71b0ebc2b6ebbdbca045da6d75ed5993

База e70b756b70afc802a7b4cf97abb558e1f8fc524b. Delivery добавляет только данный отчёт. SCENARIO_PASSED, scenario_exit=0, refresh_exit=0, refresh_stage=COMPLETE, cleanup_ok=true. Поле failure_codes содержит FT_CONTINUOUS_SCENARIO. Фильтр выделил имя из положительного маркера FT_CONTINUOUS_SCENARIO=PASS. Исходный JSON сохранён без правок. Обязательные маркеры успеха и код выхода проверены отдельно.

## Критерии

| № | Фактический результат изолированной проверки |
|---|---|
| 1 | PASS. POSTGRES_PASS, ACTIVE_PASS, RELEASE_PASS, CONTEXT_PASS, CORE_READY. Первоначальный ready 200 |
| 2 | PASS. Сервер авторизовал владельца через изолированные входы Telegram. Реальный GUI не запускался |
| 3 | PASS. Чтение защищённой сессии, проверка роли, запрет постороннему и отзыв доступа |
| 4 | PASS. Python по таймеру обвязки вызвал настоящий replace_context из проверенного комплекта. Ограниченный backing проверен по файлам и inode |
| 5 | PASS. После 310 с исходное окно истекло, новое действовало. Повторно проверены ready, ACTIVE и сессия |
| 6 | PASS. При смене совпали session_id, subject_id, роль owner и назначение STANDARD. После окна приняты прежние cookie и CSRF |
| 7 | PASS. RESTART_PASS. Core остановлен и запущен с прежней PostgreSQL Base и прежними данными сессии |
| 8 | PASS. Та же единственная квитанция и версия ACTIVE=1. Маркер владельца сохранён. Повтор начальной активации отклонён, повторного Genesis при restart не было |
| 9 | PASS. Подменённая подпись отклонена с ARTIFACT_SIGNATURE_INVALID. После восстановления входов доступны ready и сессия |
| 10 | PASS в согласованном объёме. Обычный CLI отказал тем же single-owner входам без режима. Проверки границ из 49013375182 сохранены. Новая квалификация pilot/production не проводилась |

## Авторизованные операции

Операция CR-02.session.read.v1 использует HTTP POST для чтения. Три успеха, ноль отказов. До, во время и после смены статусы 200 / 200 / 200. Ни один изменяющий запрос не повторялся автоматически. Не обнаружено дублирования установки или повреждения проверенных привязок.

По единым монотонным часам вызов replace_context длился 411,238822 мс (278334586193–278745825015 нс). Интервал запроса 278334661819–278435195631 нс целиком внутри вызова. Пересечение 100,533812 мс. Одна проба готовности после смены вернула 200. Наблюдаемого простоя нет, recovery_ms=0. Восстановление после отказа в этой серии не потребовалось.

[Предыдущее наблюдение](FT_CONTEXT_REFRESH_RESCUE_REPORT.md) остаётся в силе. Один из десяти отдельных вызовов verifier вернул 78. Одна успешная операция во время вызова замены не доказывает отсутствие краткого отказа в любой момент снятия и повторной привязки. Окончательную допустимость оценивает аудитор.

## Состав и SHA256

Собрана только тестовая обвязка. Проверены архив, подпись Ed25519, каждая позиция описи и совпадение скачанных файлов с отдельными бинарниками. Сценарий использовал абсолютный путь под verified-kit после извлечения нового kit.tar.gz, с python3 -I -B. SHA256 модуля до и после совпал. Предыдущий архив не изменялся.

| Объект | SHA256 |
|---|---|
| kit.tar.gz | 29c7f2f84db5fea9d3ba3dcb8c4bbd4cdc2cdc81e3f7959465b9a86b3a75a7b9 |
| deploy/vds/ft_context.py | dec3d9f1337f4b6531f1f7e1c857abfc1a787c3dfaa28656758bd027acd18dcb |
| KIT_SHA256SUMS | ca0b27d39e6bb418dfd4ef7dadb1c033dfefc5b55cc0e8bca702592ba2289cc8 |
| KIT_SIGNATURE | 1f700d79dcff7c3587838965df35b54fa92f973adf1d538a670bba7370fbe4fc |
| operator/provenance.json | a4e48c7041a20c53d51ba309dc7a0209c09991de5bf7a351fe10193be6c5e20b |
| Базовый PROVENANCE.json | 7138fd417bf85ef6b9f8bb6147ff6ed0d21cfd1539d16af840a5c8b5096be7a0 |
| Core | 1a6a1927908d200dacf58c1498e3a44c0ed7feaa49f8a1788fe2be87955041e1 |
| Helper | 999166396840cd069848018b2d84dc1873a5381893801949d146831d1e7a7219 |
| Offline CLI | 399532077639bdbcb316a407cb0898a1caa191d4f9622c92c6b846ed26f96aed |
| FT-context-final-PASS-49021620701.zip | 99c1e512488015e4020af679c86c989b4218158554fb2347b315c2c2b6002ede |

Все три бинарника из [16635925201](https://github.com/Burn2288/Genezis-Platform/actions/runs/49017230113/artifacts/16635925201). Rust 1.85.0 release. Ранее подтверждены compiler-artifact features default, ft-continuous, ft-provisioning. Исходники и деревья соответственно

- Core 9b1d4dc224087c324c4377fca06f1ec039e1d688 / 6c4c07663e9d38dde5d90efd2c58c7cb80c22523
- Helper 5a1d398cd74e0309a7ea8aa1e112d6917af4909b / aae9c7a4ad52b09aebb9416cddad912f85f924ee
- CLI 2463de698165e48017431c24db96fafc2ea12eb8 / fe813f809633a7a7edcfc1ef7d924572efa05b4c

Web из 16635840389, выход 16636809579. Четыре SQL сверены с сохранёнными миграциями исходного выпуска 48617983071. Локальная копия ZIP и GENEZIS_BACKUP совпадают, контрольные файлы также совпадают. OFFSITE_BACKUP=PENDING.

## Границы и передача

Общий модуль и restart процесса Core проверены в одноразовом Linux mount namespace. Фактические systemd timer/service, host mount namespace, namespace службы Core, перезагрузка и reboot recovery — NOT_RUN. Не проверялась непрерывная работа 30 суток. Проверки эксплуатации этих свойств остаются для контролируемого размещения. CI подписан изолированным ключом. Устанавливать этот архив как реальный выпуск нельзя.

[Runbook](FT_CONTINUOUS_RUNBOOK.md) · [Ручное восстановление](FT_RESTART.md) · [Подготовка ключей на Windows](FT_WINDOWS_KEYS.md). Ключи владельца только после приёмки. Merge и размещение требуют отдельного разрешения. VDS, main и внешняя инфраструктура не затрагивались.

production_ready=false · achieved_level=NONE · TELEGRAM_LIVE_GUI_NOT_RUN=true
