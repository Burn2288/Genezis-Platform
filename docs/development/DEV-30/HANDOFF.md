# GENEZIS-Platform — DEV-30 Handoff (`DECISION QUEUE & ADMISSION DECISIONS`)

- **Задача:** DEV-30 (Roadmap Task №25 — `DECISION QUEUE & ADMISSION DECISIONS`)
- **Исполнительная модель:** `РОЙ V3.0 — ROOT + S1–S10`
- **Уровень приёмки:** `FUNCTIONAL_TEST`
- **Текущий статус:** `READY_FOR_DEV_30_INDEPENDENT_AUDIT` (`engineering_progress=100`, независимый аудит `DEV-30` ожидает Главного аудитора №9)
- **Неизменяемые флаги контура:**
  - `audit_2`: `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`
  - `production_ready`: `false`
  - `achieved_level`: `NONE`
  - `GUI_NOT_RUN`: `false`
  - `TELEGRAM_LIVE_GUI_NOT_RUN`: `true`
  - `DEFERRED`: `F14-01`, `F14-02`, `F17-01`, `F17-02`

## 1. Идентификаторы поставки и верифицированного исходника

- **Базовый принятый DEV-29 (unchanged):**
  - Commit: `fa98139d94c41fc047fe1fdaf97470e10359a3a9`
  - Tree: `28398e2807987af51eef5c342decf6e2deef03ff`
- **Контрольный `origin/main` (unchanged):** `c77318d9363f99cfdfb9e25bf8cab41a91197348`
- **Рабочая ветка:** `dev/dev-30-decision-queue`
- **`Tested Source` (неизменяемый код и тесты после прохождения CI):**
  - Commit: `44ec062eab944d5356cbc7c68dd9a8f467d7f72c`
  - Tree: `0e9c798c9d34c0d9895153c4644cb3ad72940762`
- **Коммит архивации официальных артефактов CI (`@s10`):**
  - Commit: `e680495be545bcb413863929cad48bfb5b8e1777`
  - Tree: `2c73bc80beeabe86aaf59c9c604c0c78c879e572`
- **Официальный CI прогон (`functional-test-ci.yml`):**
  - Run Label: `dev30-functional-03`
  - Run ID: `47821005765` (Job `146635204255`), Conclusion: `success`
  - URL: <https://github.com/Burn2288/Genezis-Platform/actions/runs/47821005765>
  - Runner: `docs/development/DEV-30/run_functional.py`
  - Functional Artifact: `16060538504` (`genezis-ci-functional-dev30-functional-03-47821005765-1`, `3677` B, `sha256:883793b00f6193b2861162824a802dd28c4e1a3ab93cae306ef3a838c0e804dc`)
  - Screenshots Artifact: `16060217837` (`genezis-ci-screenshots-dev30-functional-03-47821005765-1`, `925579` B, `sha256:7321fb96950e1ccd2c94bc9afcc84884441d3612ed39672755311cdcca3c8751`)

*(Предыдущие прогоны `dev30-functional-01` `47817076964` и `dev30-functional-02` `47818813867` выявили скрытие кнопки `community-view-decision-status-btn` для статуса `SUBMITTED` в `CommunityHomeView.tsx` и отсутствие переключения на `comm-alpha` в `C07_APPLICANT_STATUS` теста `dev30_browser.mjs`; оба исправления внесены sole-editors S6 `f9fc88b2...` и S9 `44ec062e...`, после чего `dev30-functional-03` завершён `10/10 PASS`.)*

## 2. Покрытие критериев и фич (`10/10` PASS, `3/3` фич PASS)

- **Фичи:** `FC-ACCESS-QUEUE` = PASS, `FC-ACCESS-DECIDE` = PASS, `FC-ACCESS-OVERRIDE` = PASS
- **Контракты:** `CR-06.access.request.v1`, `CR-06.access.cancel.v1`, `CR-06.access.list.v1`, `CR-06.access.projection.v1` (`QUEUE`/`DETAIL`/`SELF`), `CR-07.request.decide.v1`, `CR-07.request.override.v1`, `CR-10.operation.read.v1`, а также автопостановка из `CR-05.source.submit.v1` и обогащение `CR-04.onboarding.projection.v1` (`SELF`).
- **Критерии `C01–C10`:**
  - `C01` (`DEV30_CRITERION_01=PASS`): сборка Mini App + Core (`release`/workspace `--lib`/dev25–29 smoke), раздача `/app` с жёстким CSP и вендорным `telegram-web-app.js`.
  - `C02` (`DEV30_CRITERION_02=PASS`): отправка анкеты онбординга создаёт реальную заявку `PENDING` в `AccessQueueState` над PostgreSQL (`01_decision_queue.png`).
  - `C03` (`DEV30_CRITERION_03=PASS`): фильтрация очереди (`ALL`/`PENDING`/`PROCESSED`/`APPROVED`/`DECLINED` + фильтр пространства) и карточка деталей с тремя независимыми осями (`02_request_details.png`).
  - `C04` (`DEV30_CRITERION_04=PASS`): подтверждение `APPROVE` фиксирует решение, связывает операцию (`CR-10.operation.read.v1`) и **не** подменяет независимое наблюдение Telegram (`03_approve_confirmation.png`, `04_approved_request.png`).
  - `C05` (`DEV30_CRITERION_05=PASS`): устаревший `expected_version` возвращает `409 VERSION_CONFLICT` с обновлением карточки; `DECLINE` сохраняет обязательную причину (`05_decline_confirmation.png`, `06_declined_request.png`).
  - `C06` (`DEV30_CRITERION_06=PASS`): только `Owner` выполняет пересмотр (`CR-07.request.override.v1`) с сохранением неизменяемой истории переходов (`07_owner_override.png`, `08_decision_history.png`).
  - `C07` (`DEV30_CRITERION_07=PASS`): заявитель видит актуальное решение, причину, следующий шаг и связанную операцию на `CommunityHomeView` и `OnboardingStatusView`, при независимом `TelegramMembershipObservation` (`09_applicant_status.png`).
  - `C08` (`DEV30_CRITERION_08=PASS`): ролевая и cross-tenant изоляция (`Moderator`/`Admin` override -> `403`, `Member`/`Applicant` очередь -> `403`, чужой tenant -> `404`), а также прямая подача/отмена через `CR-06.access.{request,cancel}.v1`.
  - `C09` (`DEV30_CRITERION_09=PASS`): сохранение заявок, решений, пересмотров, истории и операций в `dev11_mfa.state` (`access_queue`) через реальный `SIGTERM` перезапуск Core #1 -> Core #2 на новом порту.
  - `C10` (`DEV30_CRITERION_10=PASS`): пустая очередь (`10_empty_queue.png`), мобильная вёрстка `320px` без горизонтального переполнения (`11_mobile_320px.png`), двухколоночный desktop `1280px` + `Tab` + `prefers-reduced-motion` (`12_desktop_queue.png`), английский UI без утечек RU (`13_english_queue.png`), offline-баннер и матрица `DEV30_QUEUE_MATRIX_JSON`.

## 3. Проверенные официальные артефакты (`docs/development/DEV-30/ci/dev30-functional-03/`)

| Файл | Размер (B) | SHA-256 |
| --- | ---: | --- |
| `CI_RUN_MANIFEST.json` | 4529 | `1a06ee2c10a32d0ee9460581c38d2869e49b3831dd7a4632730c8572ae106d0e` |
| `RESULT_SUMMARY.json` | 536 | `3c6a2a8a501b48a33e7dfe71b6c8297b2eefd631e210a94d047138f185ae6ab9` |
| `functional.stdout.txt` | 2928 | `bd6580b00aa1d0dde59cd098a46ed68e18c6ba3295d70c51a4ad829e95a31b21` |
| `screenshots/01_decision_queue.png` | 77697 | `c08159268556cd4d16f28b35fab6318e4e192cc7b3b4cfb49a0e5b4d9218e5ca` |
| `screenshots/02_request_details.png` | 67344 | `46c2972da2439867660dfb75dbc6dc67afc230032e8e1254a685064e3850cfe7` |
| `screenshots/03_approve_confirmation.png` | 72483 | `06f472101c8728b4ff503a2eef3b3a9fcb624fb65fe71288d7876a04f64c973a` |
| `screenshots/04_approved_request.png` | 73113 | `bbc405c973a637d8ca520ab96b7b7c5c730ec1fb6d7f397e073a54bc8537c72c` |
| `screenshots/05_decline_confirmation.png` | 69284 | `8e2fb2355c88fa1c9ec782c3f30ee755a05f80b98972b75195ea4cf32632a518` |
| `screenshots/06_declined_request.png` | 72023 | `8f369f2fa1cb476c462f5bb2b1fb7091862b16b47f1f8a29a8a0c49b1c576e6e` |
| `screenshots/07_owner_override.png` | 66792 | `8215c01ec8ebcbb4b380943c1feede870432694632499d1cc943ae5ab033c0a6` |
| `screenshots/08_decision_history.png` | 70319 | `31008467aac1c99f997b0550c897da59c684db034a85f7af6383c20837e51ef8` |
| `screenshots/09_applicant_status.png` | 72513 | `ab728dee96d16cea275f4d311d9befbec84c3671fdc7aeac507955cc78faf022` |
| `screenshots/10_empty_queue.png` | 68700 | `79fe6c904a44790e24eb9f573fef41c7712eea88c9cda95b7055df9cfb0986f8` |
| `screenshots/11_mobile_320px.png` | 49882 | `22e781d24b1aba373c9ab25561b1fc7eb888390206359a39febf030ec4e7fdc1` |
| `screenshots/12_desktop_queue.png` | 118198 | `f7e0cd3f84da906c12334bb7a3b7a25e0b84e4098055b28ca7b6a99ecc419112` |
| `screenshots/13_english_queue.png` | 70793 | `ad618344347d3ced8526150db654f0ec34a318a3986bf93e4c677943df1ef1a1` |

## 4. Границы и чистота поставки

- Изменения защищённых путей (`docs/d2/v2/**`, `.github/**`, `scripts/ci/**`, `Cargo.toml`, `Cargo.lock`, `apps/mini-app/package*.json`, `vendor/**`, `crates/secret_resolver/**`, `docs/development/DEV-01..29/**`) относительно `fa98139d94c41fc047fe1fdaf97470e10359a3a9`: **0 файлов**.
- Изменения кода, тестов или конфигураций после `Tested Source` (`44ec062eab944d5356cbc7c68dd9a8f467d7f72c`): **0 файлов** (только архив `docs/development/DEV-30/ci/dev30-functional-03/**`, `docs/development/DEV-30/stream-10/REPORT.md`, `HANDOFF.md`, `RESULT.json`).
- Ветка `origin/main` (`c77318d9363f99cfdfb9e25bf8cab41a91197348`) и ветки `DEV-25..DEV-29` не изменялись. Слияние `DEV-25..30` ожидает приёмки Главного аудитора №9 и отдельного распоряжения владельца.
