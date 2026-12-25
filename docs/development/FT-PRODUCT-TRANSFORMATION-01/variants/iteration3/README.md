# S3-12 · Проверка мобильного интерфейса

Исходная версия `e625103e0a0ac68e55a51f679dc25be32701a076`. Одна сборка Mini App через `npm run build` прошла успешно на Node.js 24.22.3, npm 11.19.1 и Vite 6.1.0. Vite предупредил о скрипте telegram-web-app.js без type="module" и о пакете JS размером 1 422,51 кБ при пороге 500 кБ.

Все шесть исходных сценариев из `apps/mini-app/e2e` прошли отдельно с кодом 0 — `operator_activation.py`, `operator_commands.py`, `operator_home.py`, `operator_onboarding.py`, `operator_platform.py` и `operator_session.py`.

22 снимка Chromium 156.0.8078.79 через Playwright Python 1.62.0. Каждая пара показывает одну сцену при 390 × 844 и 320 × 740 пикселях. Для съёмки использованы временные копии сценариев, локальная сборка и вымышленные данные. Реальные API и Telegram не подключались. Часть страниц прокручена до нужного блока.

| Экран | 390 × 844 | 320 × 740 |
|---|---|---|
| 01-home | [390](01-home-390.png) | [320](01-home-320.png) |
| 02-create | [390](02-create-390.png) | [320](02-create-320.png) |
| 03-overview | [390](03-overview-390.png) | [320](03-overview-320.png) |
| 04-users | [390](04-users-390.png) | [320](04-users-320.png) |
| 04-users-list | [390](04-users-list-390.png) | [320](04-users-list-320.png) |
| 05-user-card | [390](05-user-card-390.png) | [320](05-user-card-320.png) |
| 06-history | [390](06-history-390.png) | [320](06-history-320.png) |
| 07-form | [390](07-form-390.png) | [320](07-form-320.png) |
| 08-confirmation | [390](08-confirmation-390.png) | [320](08-confirmation-320.png) |
| 09-commands | [390](09-commands-390.png) | [320](09-commands-320.png) |
| 10-delivery | [390](10-delivery-390.png) | [320](10-delivery-320.png) |
