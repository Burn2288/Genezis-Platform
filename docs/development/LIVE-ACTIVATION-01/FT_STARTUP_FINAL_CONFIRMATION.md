# FT-STARTUP-FINAL-CONFIRMATION — 12.12.2026

**APPLICATION_SMOKE_RESULT=FAILED · CLEANUP_RESULT=PASS · 1/1**

[Единственный запуск](https://github.com/Burn2288/Genezis-Platform/actions/runs/48966066646) проверил commit `c29b835f4a05ecb471dc4cfb76704452fac175f5`, tree `75df328202c2c62a62bd20f74cb867338c4fa7e7`. [Сохранённый результат](https://github.com/Burn2288/Genezis-Platform/actions/runs/48966066646/artifacts/16613705199).

Core работал, PostgreSQL доступен. Live, ready, HTML Mini App, 3 из 3 ресурсов и /v2/runtime вернули HTTP 200. Значение bootstrap_audience совпало. Оба synthetic-флага выключены, два привилегированных маршрута вернули 404.

Анонимный POST /v2/identity/bootstrap/first-owner отклонён с HTTP 400. Проверка требовала 401 SESSION_COOKIE_REQUIRED. Ответ не доказывает прохождение проверки сессии. Конкретная причина 400 не сохранена. Скриншот не получен, вход и работа интерфейса в браузере не подтверждены. Очистка теста и окружения прошла. Постоянного адреса нет.

Использован Core из artifact 16610359313, SHA-256 `523b1f465636e235a89dc064af2c902bdf1bea43b0b3c5fafc085f591cdb7124`. [Сохранённая копия Core](https://github.com/Burn2288/Genezis-Platform/actions/runs/48966066646/artifacts/16613735019). Web и миграции из run 48617983071. Продукт не пересобирался.

[Комплект для VDS](FINAL_DEPLOYMENT_KIT.md) описывает исходные файлы и порядок подготовки. Для установки нужны подписанный комплект с актуальными привязками доверия и поддерживаемое первичное назначение независимого проверяющего. Рабочий путь такого назначения не подтверждён. Допуска к развёртыванию нет. Main, VDS, Cloudflare, реальные секреты и Frozen D2 не менялись. production_ready=false.
