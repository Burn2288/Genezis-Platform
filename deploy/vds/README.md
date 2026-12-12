# GENEZIS: размещение operator-v1 для FUNCTIONAL_TEST

Актуальный порядок DOMAIN UPDATE от 2026-12-12, база `49626f0f`. Полный порядок комплекта, Base, входов, запуска и отзыва — [FT_PROVISIONING_RUNBOOK.md](../../docs/development/LIVE-ACTIVATION-01/FT_PROVISIONING_RUNBOOK.md). Размещение требует отдельного разрешения владельца; эта документационная правка ничего не устанавливает и не меняет во внешних системах.

Единственный публичный origin: **https://genezis-platform.jcmir.ru**. Mini App: **https://genezis-platform.jcmir.ru/app/**. WebAuthn RP ID: **genezis-platform.jcmir.ru**. Бот: **@GenezisPlatformBot**. Прежние домены не используются в активных URL, CORS, policy, RP и настройках Telegram.

`production_ready=false`, `achieved_level=NONE`. `F17-01=DEFERRED_TO_STANDARD`; `F14-01`, `F14-02`, `F17-02` остаются отложенными без PASS. Платежи не включать. Реальные DNS/HTTPS, сосуществование, Telegram GUI и финальное подтверждение не считаются проверенными этим документом.

## Границы и выбор входа

- GENEZIS Core слушает только `127.0.0.1:18080`; служба нового профиля — `genezis-ft.service`, UID/GID `10001:10001`. Конфликт UID, каталогов или портов означает остановку, а не изменение соседних служб.
- PostgreSQL 16 — отдельная БД/volume/сеть, порт только loopback, например `127.0.0.1:55433:5432`. Не публиковать 5432 на `0.0.0.0` или `[::]`. Проверить подсеть до использования compose-примера.
- **Не изменять, не останавливать и не перезапускать Xray/VPN на 443 и существующий nginx-certbot на 80.** Не добавлять конфигурацию GENEZIS в их файлы, не выполнять глобальный reload/restart nginx.
- Не менять ai-shop, его контейнеры, сети, volume и порты. Сохранить read-only снимок состояния защищённых служб до и после операторских действий; имеющийся `verify_protected_services.sh` дополняет, но не заменяет проверку Xray/VPN и nginx-certbot.
- Туннель не используется. Не устанавливать/запускать `genezis-cloudflared.service`, не выполнять `cloudflared service install`, не создавать tunnel DNS routes. Существующий неиспользуемый tunnel reserve, его credentials и настройки оставить неизменными.

Владелец и оператор сначала выбирают один допустимый путь HTTPS:

| Вариант | Условие допуска | Размещение нового proxy |
|---|---|---|
| Существующий SNI router | Он уже поддерживает точный hostname и маршрутизацию отдельного TLS backend без нарушения Xray/VPN; владелец явно разрешил добавить только маршрут GENEZIS | TLS backend `127.0.0.1:18444`, Core `127.0.0.1:18080` |
| Дополнительный выделенный IPv4 на том же VDS | Провайдер назначил адрес; Xray и остальные службы **не** bind `0.0.0.0:443`, `[::]:443` с dual-stack или этот новый адрес; IP:443 действительно свободен | Новый proxy bind только `ПОДТВЕРЖДЁННЫЙ_ДОПОЛНИТЕЛЬНЫЙ_IP:443` |

Наличие Xray/REALITY само по себе не означает наличие совместимого SNI router. Не внедрять новый router и не менять режим VPN ради приложения. Если router несовместим, а Xray занимает wildcard 443, дополнительный IPv4 не решает конфликт: сообщить единый блокер ROOT и остановить вход. Не освобождать порт остановкой Xray и не использовать другой публичный домен/туннель как обход.

## Действия владельца: IPv4, DNS, сертификат, бот

1. Сверить публичный IPv4 по панели VDS и сетевым адресам узла. `82.47.160.192` — предварительный кандидат, **не подтверждённый** результат проверки. Для дополнительного IP отдельно подтвердить назначение и маршрутизацию на этот VDS.
2. Проверить NS делегирования `jcmir.ru` и SOA авторитетной зоны. Только если REG.RU обслуживает действительные NS, добавить в его DNS-панели A `genezis-platform` → подтверждённый адрес, TTL 300–600. Иначе использовать панель фактического DNS-провайдера. Не менять NS или записи других имён. Для этого hostname исключить конфликтующий CNAME/неподтверждённый AAAA.
3. Сверить ответы авторитетного DNS и двух независимых резолверов. Примеры будущих read-only проверок (не выполнялись):

   ```sh
   dig NS jcmir.ru +short
   dig SOA jcmir.ru +short
   # AUTH_NS — предварительно проверенный авторитетный NS зоны
   dig @"$AUTH_NS" genezis-platform.jcmir.ru A +noall +answer
   dig @1.1.1.1 genezis-platform.jcmir.ru A +short
   dig @8.8.8.8 genezis-platform.jcmir.ru A +short
   dig genezis-platform.jcmir.ru AAAA +short
   ```

4. Выпустить HTTPS-сертификат с SAN `genezis-platform.jcmir.ru` только через DNS-01. Использовать отдельный ACME state и TXT `_acme-challenge.genezis-platform.jcmir.ru` у авторитетного провайдера. Не использовать HTTP-01, TLS-ALPN-01, standalone listener, webroot существующего nginx или его renewal hooks. При ручном DNS-01 назначить ручное продление до истечения срока; не обещать автоматическое обновление.
5. В BotFather владелец `@GenezisPlatformBot` задаёт меню/Main Mini App URL `https://genezis-platform.jcmir.ru/app/` и domain там, где его требует Telegram. Секретный токен и числовой ID владельца вводит через закрытые файлы по runbook, не в Git/argv/переписку.

## Действия инженера: отдельный proxy

Ниже минимальный пример отдельного nginx-процесса для **уже согласованного TLS passthrough SNI router**. Это файл `/etc/genezis/proxy/nginx.conf`, а не include в существующий nginx. Отдельные executable/container, prefix, PID, конфигурация и журнал не должны затрагивать nginx-certbot. Пример не является командой на развёртывание. Убедиться, что 18444 свободен; TLS ключ root-owned 0600, каталоги без записи посторонними.

```nginx
worker_processes 1;
pid /run/genezis-proxy/nginx.pid;
error_log stderr warn;
events { worker_connections 128; }
http {
    access_log off;
    server {
        listen 127.0.0.1:18444 ssl;
        server_name genezis-platform.jcmir.ru;
        ssl_certificate /etc/genezis/tls/fullchain.pem;
        ssl_certificate_key /etc/genezis/tls/privkey.pem;
        ssl_protocols TLSv1.2 TLSv1.3;
        client_max_body_size 64k;
        proxy_http_version 1.1;
        proxy_set_header Host genezis-platform.jcmir.ru;
        proxy_set_header X-Forwarded-Proto https;
        proxy_set_header X-Forwarded-For $remote_addr;
        proxy_set_header Connection "";
        proxy_cache off;
        location /app/ { proxy_pass http://127.0.0.1:18080; }
        location /v2/ { proxy_pass http://127.0.0.1:18080; }
        location / { return 404; }
    }
}
```

`proxy_pass` без URI сохраняет исходный путь и query, включая `/app/` и API. Origin, Set-Cookie и CSRF передаются штатно; не переписывать их и не вводить CORS wildcard. Только сервер определяет роли и проверяет сессию. Служебные OP/health listener и fixture endpoints не публиковать; synthetic capabilities должны оставаться выключены. Перечень необходимых Telegram endpoints сверить с действующим Core до допуска; если ему нужен иной путь, согласовать точный маршрут, не открывать весь backend вслепую.

Для варианта с дополнительным IPv4 заменить **только строку listen** на `listen ПОДТВЕРЖДЁННЫЙ_ДОПОЛНИТЕЛЬНЫЙ_IP:443 ssl;`, сохранив привязку к одному IP. Не добавлять `listen 443`, `0.0.0.0`, IPv6 wildcard или 80. Для router с уже существующим TLS termination этот TLS backend пример напрямую не подходит: оператор должен подтвердить поддерживаемый upstream/Host/HTTPS contract, не включать двойную TLS termination наугад.

После отдельного разрешения создать только каталоги GENEZIS и проверить отдельную конфигурацию, например `nginx -t -p /opt/genezis-platform/proxy/ -c /etc/genezis/proxy/nginx.conf`. Запускать отдельный процесс/unit с этим prefix/config/PID; не `systemctl reload nginx`. Каталог `/run/genezis-proxy` должен создавать собственный unit при старте. Конкретный executable и зависимости проверяет оператор; данный проход не устанавливает nginx и не создаёт proxy unit.

## Размещение, приватные входы и проверки

Применять только [текущий runbook](../../docs/development/LIVE-ACTIVATION-01/FT_PROVISIONING_RUNBOOK.md): проверенные feature Core и helper Base, WEB/MIGRATIONS из прежнего проверенного архива, новая подпись реальным операторским ключом с независимым public key. Одноразовый CI kit не пригоден как доверенный VDS release. Не запускать прежний bootstrap/deploy/tunnel activation sequence и не копировать старый pilot config без проверки нового origin/RP, физических путей и связанных подписей/digests.

- Release: `/opt/genezis-platform/releases/<release_id>/{signed,runtime,operator}`, `current` указывает на этот новый комплект.
- Приватный вход installer: root-owned каталог 0700 и файлы 0600; действительные TLS/DB/recovery/OP/policy, owner credential и `secrets/ft_allowlist` с заранее разрешённым ID. После установки runtime secrets принадлежат `10001:10001`, каталоги 0700, файлы 0600. Ничего из этого не публиковать в репозитории/логах.
- `GENEZIS_FT_PROFILE=operator-v1` и non-default feature `ft-provisioning`; отдельная пустая Base создаётся S5 helper ровно один раз. Никаких SQL-вставок owner/READY, фиктивных approvals или повторов при неопределённом commit.
- Сначала проверять локальные `/health/live`, `/health/ready`, HTML `/app/`, фактические ресурсы и `/v2/runtime`. Учитывать окно context ≤300 секунд и authorization 1 час; поддерживаемое продление и реальные OP/recovery/config activation — обязательные предпосылки, gates не отключать.
- Только после локальной проверки и разрешения маршрута проверять с внешней сети сертификат/hostname без `-k`, HTML/ресурсы и runtime; public DB отсутствует. Например `curl --fail --silent --show-error --output /dev/null https://genezis-platform.jcmir.ru/app/`. Не выводить в публичные отчёты auth payload/cookies/DSN/приватные журналы.
- Финально владелец открывает Mini App из Telegram, получает owner session, проверяет основную функцию. Инженер подтверждает отказ постороннему и отзыв прежней сессии, неизменность постоянного owner marker и отсутствие synthetic endpoints. Реальный GUI до этого — `NOT_RUN`.

При отказе остановить только новый GENEZIS unit/отдельный proxy и закрыть только его маршрут. Сохранить Base/секреты; не выполнять массовый restart/compose down, не трогать Xray/VPN, nginx-certbot, ai-shop или tunnel reserve. Возврат прежнего release требует отдельной проверки совместимости БД.

## Сохранённая история

[README до DOMAIN UPDATE на 49626f0f](https://github.com/Burn2288/Genezis-Platform/blob/49626f0f/deploy/vds/README.md) и ранее принятые свидетельства остаются историей, не текущей инструкцией активации. Первый изолированный отказ, точные source/tree/artifact SHA и границы проверенного сохранены без изменения в runbook. Только ROOT фиксирует результат нового финального сценария; этот проход не запускал проверки или внешние действия.
