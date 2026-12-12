# FUNCTIONAL_TEST: комплект контролируемого развёртывания

Подготовка, не разрешение deployment. Main, VDS, Cloudflare и реальные секреты не изменялись. `production_ready=false`, `achieved_level=NONE`. Final smoke ещё не выполнен: его фактический source/run/result добавляет ROOT в итоговый отчёт. HTTP/скриншот не означают успешный вход владельца или готовность provisioning.

## Зафиксированные bytes и сохранение

| Вход | Точная идентичность |
| --- | --- |
| Исправленный Core | Source `a99afdf659a18ec1ad86c64d45ed0db7dbc11111`, tree `b06a8be52b26b1061ea088b29d66e1f62f8b659a` |
| Core SHA256 | `523b1f465636e235a89dc064af2c902bdf1bea43b0b3c5fafc085f591cdb7124` |
| Бинарник и provenance | [artifact 16610359313, run 48958723593](https://github.com/Burn2288/Genezis-Platform/actions/runs/48958723593/artifacts/16610359313), имя `ft-startup-rescue-core-48958723593` |
| Исходные web/migrations | [release run 48617983071](https://github.com/Burn2288/Genezis-Platform/actions/runs/48617983071), source `638aba1dc20242ed5c0fbea901820aac131bf445`, tree `be73ffcbc23e1158fb72f42ae055f332d454b488` |
| Исходный archive SHA256 | `ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a` |

Старый archive **не содержит исправленный Core**. Final job выбирается marker `FT_STARTUP_RESCUE_CONFIRMATION: reuse-core …`: проверяет оба набора bytes и повторно сохраняет выбранный Core/checksum/provenance отдельным artifact `ft-startup-rescue-core-<final_run_id>` на 7 дней. Это обновляет доступность копии, но не превращает её в подписанный runtime-release.

До истечения GitHub artifacts владелец/оператор должен сохранить публичные binary, `.sha256`, `PROVENANCE.json`, исходный archive и его checksum в согласованном долговременном хранилище. Не класть туда runtime secrets. Проверять Core не только по приложенной `.sha256`, но и по указанному выше независимому pinned hash. Отсутствующий/просроченный artifact — явная блокирующая предпосылка, не повод незаметно пересобирать продукт.

Пример локального получения, без запуска продукта или изменения сервера:

```sh
gh run download 48958723593 --repo Burn2288/Genezis-Platform --name ft-startup-rescue-core-48958723593 --dir corrected-core
(cd corrected-core && sha256sum -c genezis-core.sha256)
gh run download 48617983071 --repo Burn2288/Genezis-Platform --name genezis-release-linux-x86_64-48617983071-1 --dir original-release
```

## Минимальные эксплуатационные входы

| Вход | Поддерживаемое действие / состояние |
| --- | --- |
| Core + web | Только перечисленные проверенные bytes; исходные assets не пересобирать. Транспортный archive допускает создание новым `scripts/release/package_linux_x86_64.sh --binary … --web-dir …`; это только новый MANIFEST/checksums, **не** runtime authorization. Здесь упаковка не выполнялась. |
| PostgreSQL Base, migrations | Изолированный PostgreSQL16, TLS verify-full, CA, актуальное DB time; исходные phase0/DEV10/DEV11 и подписанная новая identity migration. История APPLIED/INSTALLED должна соответствовать действительно выполненным операциям. CI declared already-installed Base не является квалифицированным installer и не переносится SQL-снимком в VDS. |
| Runtime config | Оператор задаёт реальные deployment/provider/operator, `https://genezis.jcmir.ru`, `/app/`, loopback Core `127.0.0.1:18080`, PostgreSQL `127.0.0.1:55433`, разрешённые origins и versioned refs. ACTIVE revision/body/digest/deployment/version должны совпадать. SHA policy/registries — от **канонических смонтированных bytes**. |
| Release/trust | Новый нормативный `release.json`, signed SBOM/файлы/locks, migration plan и отдельный ReleaseAuthorization должны связывать исправленный Core hash, web/migrations и точный product source/tree. Независимый trusted issuer registry, current validity, настоящий readonly registry mount и root-owned protected verifier context обязательны. Нельзя заменить bin внутри старого подписанного дерева. |
| Provider policy | Владелец может штатно предоставить зарегистрированные Telegram client/domain, issuer/public keys и ограниченную policy; оператор монтирует согласованные versioned files. Временные CI ключи, loopback provider mock и его trust не экспортируются в VDS. |
| Reviewer | Реальный независимый reviewer, его provider identity, допустимые scopes и легитимный FactorState. Test-only `reviewer.rs` и прямая SQL-запись начального R1 фактора **не являются VDS provisioning CLI**. Поддерживаемый первый вне-fixture путь пока не подтверждён; это явный блокер, а не обещание автоматического onboarding. |
| Owner | Оператор задаёт одобренный Owner Telegram ID, но это не Tenant authority. Нужны действительный provider proof, native bootstrap/nomination/factor/review/consume. Первый посетитель не становится владельцем; SQL authority/approval seeds запрещены. |
| Bot credentials | Владелец может предоставить собственные platform bot token, webhook secret и ID через существующий `deploy/vds/install_tokens_prompt.sh`: hidden TTY, UID10001/0600/versioned leaves. Это не создаёт provider registration, reviewer factor или release trust. Не передавать секреты argv/чатом. |
| Recovery/OP/custody | Реальные проверенные recovery state/trust, OP store/current deployment, закрытый custody root, часы и доверенные предки. Fixture genesis/OP test roster не переносить как эксплуатационные полномочия. Нужны согласованные первоначальные cold/OP inputs. |
| Cloudflare connector | Только существующий `genezis-platform` и согласованный домен; изолированный `genezis-cloudflared.service`, token через штатный private env file. Существующий общий `cloudflared.service` и прочие VDS сервисы неприкосновенны. Никаких изменений сейчас. |

## Поддерживаемый путь и незакрытый разрыв

Проверка уже подготовленного нормативного bundle поддерживается `genezis-core artifact verify` с manifest/authorization/trust и release-root; последующий startup повторяет проверки. Транспортный packager сам не выпускает ReleaseAuthorization и installed-verifier context. Обнаруженные producers `create_signed_test_release*` и `live_activation_fixture.mjs` предназначены для объявленных изолированных тестовых trust inputs. Они **не** являются подтверждённым операторским signer/installer реального deployment.

Следовательно, поддерживаемый полный путь создания первого доверенного эксплуатационного bundle/installed context и первичного reviewer/cold/OP provisioning должен быть явно установлен перед разрешением VDS. Владелец может вручную предоставить реальные credentials, provider registration и утверждённые публичные trust/policy данные; это не разрешает изготовить фиктивную подпись, вручную отметить миграцию выполненной или посеять approval/authority.

Существующий `genezis-core.service` также нельзя считать готовым final launcher без сверки: он не передаёт все проверенные recovery/OP/CA inputs и не доказывает доступ UID10001 к обязательным root0600 verifier files. Не менять их на0644/UID10001: это нарушит custody. Требуется заранее проверенная эксплуатационная модель доступа и действительные protected mounts, а не отключение gates.

## Порядок после отдельного разрешения владельца

1. Сохранить и сверить bytes/provenance. Получить disposition по указанным provisioning gaps; не начинать новую реализацию автоматически.
2. Вне VDS подготовить операторски авторизованный новый подписанный bundle с исправленным Core; проверить его существующим verifier. Сохранить также manifest/checksums/ReleaseAuthorization/trust, не только tar checksum.
3. Зафиксировать backup/совместимый rollback и точный набор initial inputs. Старый Core638 с известным numeric-binding дефектом не считать безопасным rollback для canonical Base.
4. Только после разрешения выполнить существующие изолированные VDS процедуры с проверенным launcher/config, не затрагивая сторонние services; не переносить CI secret/private state. Здесь эти команды не выполнялись.
5. Проверить actual live/ready200, `/app/`, все необходимые assets, `/v2/runtime`200, запрет неавторизованных полномочий и privileged synthetic routes. Затем владелец вручную проверяет официальный вход. Не объявлять real Telegram PASS по mock/скриншоту.

Даже успешный final smoke сам по себе допускает только review. При неподтверждённом первом provisioning честная диспозиция — `STARTUP_CONFIRMED_WITH_EXPLICIT_PROVISIONING_BLOCKER`, а не автоматический deployment.
