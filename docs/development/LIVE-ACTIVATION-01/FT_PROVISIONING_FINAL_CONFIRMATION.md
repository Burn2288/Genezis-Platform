# FT-PROVISIONING-FINAL-CONFIRMATION · 12.12.2026

**READY_FOR_CONTROLLED_FUNCTIONAL_DEPLOYMENT_REVIEW**

[Единственный запуск](https://github.com/Burn2288/Genezis-Platform/actions/runs/48989644065) 1/1 · [JSON](https://github.com/Burn2288/Genezis-Platform/actions/runs/48989644065/artifacts/16622864755) · [бинарники](https://github.com/Burn2288/Genezis-Platform/actions/runs/48989644065/artifacts/16623730616) · [новый web](https://github.com/Burn2288/Genezis-Platform/actions/runs/48989644065/artifacts/16623785288) · [изолированный комплект](https://github.com/Burn2288/Genezis-Platform/actions/runs/48989644065/artifacts/16623930044). Хранение 7 дней. Delivery добавляет только этот отчёт. Tested source и все SHA256 приведены ниже.

После исправления наблюдателя пройден изолированный сценарий. PostgreSQL Base schema 3 и Core ready, подписанный тестовый Telegram-вход заранее заданного владельца, штатная серверная сессия, HTML и ресурс Mini App с cookie владельца, runtime operator-v1, отказ чужому ID и неверной подписи, неизменный единственный владелец, закрытые публичные provisioning routes, отзыв доступа и 403 по выданной ранее cookie и новому входу. Новый допущенный участник получил member. Очистка успешна. Сценарий HTTP не открывает авторизованный браузер. Скриншота владельца нет. Telegram GUI и внешний HTTPS не проверялись.

Core и helper из [16615690313](https://github.com/Burn2288/Genezis-Platform/actions/runs/48970473178/artifacts/16615690313) проверены по SHA256. Только Mini App требовала пересборки. EntryGate.tsx содержал старую ссылку дважды в index-DxDEfw09.js. SQL сохранён. Скрипт проверил шаблон отдельно от изолированного loopback origin. Публичный origin https://genezis-platform.jcmir.ru, RP ID genezis-platform.jcmir.ru, Mini App https://genezis-platform.jcmir.ru/app/. OP остаётся отдельным закрытым адресом без публичной записи. Изменены deploy/vds/config.pilot.json, bootstrap_vds_env.sh, deploy_release.sh, install_tokens_prompt.sh, verify_live_vds.sh, apps/mini-app/src/screens/EntryGate.tsx, scripts/release/ft_package.sh, workflow и runner FT.

[Порядок размещения](FT_PROVISIONING_RUNBOOK.md) · [HTTPS и SNI](../../../deploy/vds/README.md). Пользоваться новым web. CI-подпись только для изоляции. После разрешения сформировать свежие подписанные операторские входы, пересчитать digest конечной конфигурации и политик после подстановки закрытых путей. template_sha256 относится только к шаблону. Проверить IPv4, NS/SOA, доступность безопасного входа на 443 до создания A. Существующий SNI-маршрут допустим только при подтверждённой совместимости. Резервный вариант — отдельный IPv4 на том же VDS при отсутствии wildcard-конфликта. При конфликте остановиться. DNS, HTTPS, BotFather, VDS, Cloudflare и main не менялись. Нужны отдельные решения на merge и размещение.

production_ready=false · achieved_level=NONE · audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST · TELEGRAM_LIVE_GUI_NOT_RUN=true

## Результат GitHub Actions

```json
{
  "task": "FT-PROVISIONING-FINAL-CONFIRMATION",
  "source": "6f46b42c2f999e360b8327efe90f902ee7df8d6e",
  "tree": "341415604147429bddbee10b1570b147d9de5aa5",
  "original_archive_source": "638aba1dc20242ed5c0fbea901820aac131bf445",
  "original_archive_tree": "be73ffcbc23e1158fb72f42ae055f332d454b488",
  "original_archive_sha256": "ed83511fb6ad7224f185d3ed6f46a6525843549c21ae5a89e28a3efc557fcd3a",
  "original_archive_run": 48617983071,
  "status": "SCENARIO_PASSED",
  "scenario": "PASS",
  "cleanup_ok": true,
  "failure_codes": [],
  "phases": [
    "namespace_mount",
    "namespace_etc",
    "namespace_inputs",
    "namespace_target",
    "prepare_namespace",
    "prepare_database",
    "prepare_tools",
    "prepare_external",
    "prepare_mock",
    "prepare_release",
    "prepare_pilot",
    "prepare_config",
    "prepare_resolver",
    "prepare_verifier_mounts",
    "prepare_recovery",
    "prepare_core_start",
    "prepare_core_ready",
    "prepare_webapp_wire",
    "prepare_complete",
    "namespace_collect"
  ],
  "signing_profile": "ISOLATED_CI_TEST_KEY_NOT_DEPLOYMENT_AUTHORITY",
  "real_telegram_gui": "NOT_RUN",
  "production_ready": false,
  "template_sha256": "8f171e0f7a054fdbfdbc0dd94b49055b5541957cfe247029f4342849081ada6a",
  "deployment_origin": "https://genezis-platform.jcmir.ru",
  "retained_artifact": 16615690313,
  "web_source": "6f46b42c2f999e360b8327efe90f902ee7df8d6e",
  "web_sha256": {
    "index.html": "0145f4408bc1d8d6aa7f7e31aa3b523b71948dc6d15ed0b57137175265694ee4",
    "assets/index-B9bLfAsM.css": "c5f64f60e51f56d13cdbeeccac04e729838fdb13187c86990f67a0cf0a8d3748",
    "assets/index-N15Y-Qco.js": "ceb9e2b773dd51d97cac7c82d3e9b337f8f0460d570faf88718c73d0dab8f49a",
    "vendor/telegram-web-app.js": "baa788a6f686f4238db1b82ce8e76470930af7411b18b521ebb95a2c1480a267"
  },
  "core_source": "447d91ab40a982438a605f409487f581081aaa2b",
  "core_tree": "5afd90bed2e219f7ddaf346a66df1cb980410c16",
  "core_sha256": "9bbc2a3cbe29fd4ca932bcdfd41858786e4effe32d709380984651b344462dd0",
  "base_helper_sha256": "67e0242159f106a8667447fab4e5037b5014366fd768156bcc08e218d136f590",
  "toolchain": "1.85.0",
  "kit_retained": true,
  "kit_archive_sha256": "5e4daf13b3960b37cfa7846a4508dac448438d7abb8c2f3808c19cccb0e7309d",
  "scenario_exit": 0,
  "last_stage": "ft-provisioning-single-scenario",
  "cleanup_errors": []
}
```
