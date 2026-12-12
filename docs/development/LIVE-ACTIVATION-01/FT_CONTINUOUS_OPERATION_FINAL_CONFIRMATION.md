# FT-CONTINUOUS-OPERATION-FINAL-CONFIRMATION · 12.12.2026

**BLOCKED_CONTEXT_REFRESH** · 1/1 · FUNCTIONAL_TEST · production_ready=false · achieved_level=NONE · TELEGRAM_LIVE_GUI_NOT_RUN=true

[Единственный запуск](https://github.com/Burn2288/Genezis-Platform/actions/runs/49017230113) · [Структурированный результат](https://github.com/Burn2288/Genezis-Platform/actions/runs/49017230113/artifacts/16635716321) · [Бинарники](https://github.com/Burn2288/Genezis-Platform/actions/runs/49017230113/artifacts/16635925201) · [Изолированный комплект](https://github.com/Burn2288/Genezis-Platform/actions/runs/49017230113/artifacts/16635556661)

## Что подтверждено

Exact Tested Source 9b1d4dc224087c324c4377fca06f1ec039e1d688, tree 6c4c07663e9d38dde5d90efd2c58c7cb80c22523. Исправление 17f85cc2 присутствует. Rust 1.85.0, release, Cargo compiler-artifact для genezis-runtime фактически содержит default, ft-continuous и ft-provisioning. Пересобран Core, отдельно скомпилирован тестовый сценарий. Граничные проверки подписанных окон сохранены из 49013375182.

| Критерий | Наблюдение |
|---|---|
| 1. Запуск | PASS. Дочерний Core работал до cleanup |
| 2. Готовность | PASS. CORE_READY, live 200, ready 200 |
| 3. Рабочие операции | Частично. Вход владельца и получение cookie и CSRF пройдены до вызова обновления |
| 4. Автообновление | FAIL. FT_CONTEXT_REFRESH_FAILED |
| 5. После 300 секунд | Не подтверждено |
| 6. Сохранение сессии | Не проверено после смены контекста |
| 7. Restart с существующей Base | Не достигнут |
| 8. Отсутствие повторной активации | Исходный отказ повтора пройден. Сверка той же квитанции после restart не достигнута |
| 9. Неверные подписанные входы | Проверка подмены при restart не достигнута |
| 10. Обычный режим | Сохранены ранее принятые границы. Default CLI отверг single-owner входы в текущем сценарии |

## Локализация

POSTGRES_PASS, ACTIVE_PASS, RELEASE_PASS, CONTEXT_PASS, CORE_READY. Последняя фаза подготовки prepare_complete. При отказе Core running=true, exit_code=null, signal=null, оба HTTP-запроса успешны. Код 101 принадлежит тестовому процессу. cleanup_ok=true, cleanup_errors пуст. Это иной отказ, чем прежняя недоступность Core. Причинность прежнего отказа ретроспективно не доказана.

[Ветка ошибки](https://github.com/Burn2288/Genezis-Platform/blob/9b1d4dc224087c324c4377fca06f1ec039e1d688/crates/runtime/tests/live_activation_fixture/mod.rs#L2475-L2505) однозначно указывает на неуспешное завершение запущенного дочернего Python-процесса. В проверенном исходнике stderr и stdout отключены, статус заменён общей ошибкой. Нельзя установить, какой внутренний шаг прервался, дошло ли выполнение до renew или смены mount. Работоспособность первоначального контекста не доказывает его обновление. Проверка границ renew и состава подписанного комплекта прошла. Фактическое ограничение числа backing files не подтверждено. Systemd timer/service, восстановление после остановки Core и перезагрузка машины не проверены.

После запуска в Delivery добавлена только диагностика fixture и обработчика результата плюс этот отчёт. При исключении дочерний процесс возвращает отдельный код этапа 40–52 без текста исключения. Синтаксис Python и разбор искусственного кода проверены. Эти коды не относятся к прошедшему запуску. Повторного сценария не было. Для точного внутреннего шага нужен отдельно разрешённый узкий прогон обновления с сохранёнными бинарниками.

## SHA256 и происхождение

- Core 1a6a1927908d200dacf58c1498e3a44c0ed7feaa49f8a1788fe2be87955041e1 из Tested Source.
- Helper 999166396840cd069848018b2d84dc1873a5381893801949d146831d1e7a7219 из 16633808045, source 5a1d398cd74e0309a7ea8aa1e112d6917af4909b.
- CLI 399532077639bdbcb316a407cb0898a1caa191d4f9622c92c6b846ed26f96aed из 16630619346, source 2463de698165e48017431c24db96fafc2ea12eb8.
- Web 16631062926, сохранённый результат 16635840389. Четыре миграции из исходного выпуска 48617983071.
- Новый kit.tar.gz 381a9076c9daaa9407aea809f429c7a2a38d51ee7dfc0d684800af576db35cd4. Подпись inventory сверена с изолированным публичным ключом, сверены SHA256 записей и состав.
- FT-continuous-NOT-READY-49017230113.zip 26d4d20e4a5da9e0cee674131282c4dce3d8c46dd508e72fe40561155524441f. Локальная копия и GENEZIS_BACKUP совпадают. Не устанавливать.

[Runbook](FT_CONTINUOUS_RUNBOOK.md) · [Windows](FT_WINDOWS_KEYS.md) · [Restart](FT_RESTART.md). Реальные ключи, размещение, VDS, DNS, Telegram и merge не затрагивались.
