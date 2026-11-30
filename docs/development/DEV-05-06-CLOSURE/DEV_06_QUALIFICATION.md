# DEV-06 — подготовленная независимая квалификация X6

S2 подготовил исполняемую инструкцию; независимый запуск и аудиторский вердикт **не выполнены этим потоком**. Workflow проверяет механизмы FUNCTIONAL_TEST и unavailable production ports. Успешный Actions job не присваивает audit_1, audit_2, READY, achieved_level или разрешение merge. Код DEV-01…06 и frozen D2 не изменяются.

## Зафиксированные входы

| Объект | Commit | Tree |
| --- | --- | --- |
| Проверяемый source X6 и checker | `ec2534650b3b61b9c6fa7c281153ac7987bee980` | `c7b66b4970b93c7e907778cf18e05d4d1dd427c1` |
| Исторический delivery D6 | `88bbec838000f2a39eebfb95d84ad554b3348327` | `2933bf22ee78f572cae42579d263d5e9de3740a7` |
| Frozen D2 subtree | — | `edc8f929ceea476e7a3a269e6417b69d10247f5f` |

Программы тестов, fixtures, требования, dependency lock и внешние saved probes берутся из X6, не из движущейся рабочей ветки. D6 используется только как точная историческая ссылка для проверки сохранности всех 6871 записей X6 по path/mode/type/blob. Его старые журналы не подставляются вместо нового исполнения.

Контрольный workflow и collector имеют отдельный commit — `github.workflow_sha`. Они загружаются вторым checkout по этому точному объекту; job фиксирует его в RUN_CONTEXT.json. Аудитор до запуска проверяет этот commit, затем сверяет его с фактическим workflow_sha артефакта. Самоссылочный commit SHA в документ не встраивается.

Файлы для проверки:

- `.github/workflows/dev06-independent-qualification.yml` — единственное событие `workflow_dispatch`, без push/PR/schedule/workflow_run triggers, без автоматического вызова аудитора.
- `evidence/qualification/collect_outputs.py` — read-only preflight, проверка фактических результатов и guarded staging.
- `evidence/qualification/EXPECTED_ARTIFACTS.json` — ожидаемые группы/числа и выходы.
- `evidence/qualification/test_collect_outputs.py` — offline проверки collector; они не исполняют Core/runner и не заменяют независимый run.

## Проверка и разрешение запуска

Главный аудитор лично рассматривает workflow, collector, исходные требования D2 и весь X6 checker `docs/development/DEV-06/evidence/run_checks.py` с вызываемой им цепочкой DEV-01…05. Повторное исполнение инженерной программы — доказательство исполнения; независимый вердикт дополнительно требует содержательной проверки её соответствия норме и рассмотрения дополнительных контрактных проб S3.

Все Actions зависимости закреплены полными Git SHA: checkout `11bd71901bbe5b1630ceea73d27597364c9af683`, setup-python `a26af69be951a213d495a4c3e4e4022e16d87065`, upload-artifact `ea165f8d65b6e75b540449e92b4886f43607fa02`. Их существование проверено через GitHub API. Доступ job — только `contents: read`; checkout не сохраняет credentials. Нет push, deployment, merge, runtime secret или дополнительных AI sessions.

**Ограничение размещения GitHub:** [workflow_dispatch](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_dispatch) доступен, когда файл workflow существует на default branch hosting-репозитория. Добавление файла только в integration-ветку Genezis не даёт обещания немедленного dispatch; main пока запрещено менять. Для запуска до merge независимый аудитор может по своим полномочиям разместить ровно этот workflow и collector в default branch отдельно контролируемого auditor-hosting репозитория и выбрать проверенный ref. Workflow поддерживает это: control checkout использует текущий hosting-репозиторий, source checkout явно фиксирован на `Burn2288/Genezis-Platform` и X6. Поток S2 не создаёт hosting repo, не меняет чужой default branch и не запускает workflow. При отсутствии разрешённого hosting — честный блокер, без обхода push-trigger.

На hosting default branch должны присутствовать workflow и collector по указанным путям; на выбранном ref — их проверенная версия. Репозиторий Genezis публичный; отдельные credential secrets не нужны. При копировании пакета сохраняется содержимое файлов, записывается исходный preparation commit и новый hosting control commit. Любое изменение программы требует нового review.

Только после review/утверждения аудитор сам выполняет в своём окружении (это инструкция, S2 команды не исполняет):

```sh
gh workflow run dev06-independent-qualification.yml --repo AUDITOR/HOST --ref REVIEWED_BRANCH_OR_TAG
gh run list --repo AUDITOR/HOST --workflow dev06-independent-qualification.yml --event workflow_dispatch
gh run view RUN_ID --repo AUDITOR/HOST --log
gh run download RUN_ID --repo AUDITOR/HOST --name dev06-independent-x6-RUN_ID-RUN_ATTEMPT
```

Записать run URL, job URL, run attempt, actor, hosting commit/tree, время и проверенную независимую роль. Перед и после dispatch сверить выбранный ref с просмотренным commit. Если фактический workflow_sha не совпал, run не является исполнением утверждённой программы. В исходном Genezis команды применимы только после отдельно разрешённого появления workflow на default branch; эта инструкция такого разрешения не выдаёт.

## Окружение и точная команда

GitHub-hosted `ubuntu-22.04`, nonroot host runner, Docker и реальные изолированные volumes. Дистрибутив даёт glibc2.35; образ/strace/custody helpers остаются из принятой source-pinned цепочки. Не использовать fakeroot или подмену UID/mode. TTL выполняется реально не менее 60 секунд; весь job ограничен 150 минутами, вложенный legacy runner — собственными исходными timeout.

Установка Rust/Cargo **1.85.0** через rustup minimal, без dependency/cache подмен. Python **3.12** через pinned setup-python. Отдельный `python -m venv --copies`, не symlink; signing packages строго из X6 `docs/development/DEV-05/fixtures/requirements.txt`: cryptography46.0.4, rfc8785 0.1.4, cffi2.1.1, pycparser3.12. Нет fallback на старый pycparser или другую Python minor. Ошибка установки означает инфраструктурный отказ, не продуктовый PASS/FAIL.

Штатная source-pinned команда внутри workflow:

```sh
python source/docs/development/DEV-06/evidence/run_checks.py \
  --repo "$GITHUB_WORKSPACE/source" \
  --source-sha ec2534650b3b61b9c6fa7c281153ac7987bee980 \
  --source-tree c7b66b4970b93c7e907778cf18e05d4d1dd427c1 \
  --checker-sha ec2534650b3b61b9c6fa7c281153ac7987bee980 \
  --qualification-authorized --output "$RUNNER_TEMP/dev06-replay" \
  --cargo-home "${CARGO_HOME:-$HOME/.cargo}" --rustup-home "${RUSTUP_HOME:-$HOME/.rustup}" \
  --signing-python "$RUNNER_TEMP/dev06-signing/bin/python"
```

Флаг qualification-authorized разрешает исполнение проверенной программы после решения аудитора; не является аудиторским PASS. Python assertions включены. Вложенная неизменённая цепочка создаёт свежие source/target, выполняет `cargo build --workspace --release --locked` и workspace tests. Извлечённые source bytes/modes/types проверяются против X6; старые compiled binaries и старые выходы D6 не используются. Signing material создаётся заново по текущему UTC для живых expiry-проб. Бинарные хеши могут отличаться от инженерной среды; битовая воспроизводимость не была критерием.

## Ожидаемые фактические группы

| Группа | Проверяемый результат |
| --- | --- |
| Rust ordinary | 254 фактических `... ok`; все 209 принятых имён/кратностей сохранены, 45 новых обычных тестов; inventory всего 257 |
| Isolated | Три discovered ignored теста исполняются явно: real UID10001 resolver corpus, настоящий TTL60s, installed startup; ignored в обычном cargo не засчитывается за исполнение |
| Startup | Пять отдельных real installed cases: valid, pilot, invalid_config, invalid_release, missing_secret; каждый запускает третий isolated test |
| A–N | Все 35 строк имеют фактические executed bindings/evidence, нет NOT_RUN/missing_bindings |
| Legacy CLI | 89 прежних cases, девять auditor probes, 31 R1 control; expected/actual совпадают |
| Другие регрессии | 66 snapshot variants, 35 path controls, 151 vectors, 12 findings, 86 audit probes, 106 UTC cases, 49 directory cases |
| Source/evidence | 6871 source entries; 1435 allowlisted output files, 1434 output hashes плюс RESULT.json |
| Границы | Никакого candidate/SQL execution, лишнего exec/network/write; actual UID10001/0600, read-only custody и NO_XDEV; production READY=false, downstream authority/CAS/audit unavailable |

У isolated count нет арифметики «3 обычных PASS»: resolver и TTL запускаются отдельно по одному, третий тест запускается в пяти startup cases. Все имена/коды и сырые stdout/stderr/trace сохраняются, а не только суммарные числа. Пилотная форма синтетических данных не подтверждает pilot launch или реальную внешнюю authority.

## Выходы и проверка независимого run

Artifact называется `dev06-independent-x6-<run_id>-<run_attempt>` и хранится Actions 30 дней. Для длительного хранения аудитор скачивает, проверяет и публикует evidence в GitHub согласно процедуре закрытия. Zip не содержит scratch source/target, исполняемых файлов, ABI libraries, signing material или resolved secret values.

Внутри:

- `RUN_CONTEXT.json`: точные X6/D6, фактический workflow_sha и run identity, preflight-only status.
- `REVIEW_MANIFEST.json`: проверки чисел/сырых hashes, недостающие/заблокированные пути, хеш каждого staged output. Успех имеет статус `REPLAY_CHECKS_COMPLETE_AUDITOR_VERDICT_PENDING`; audit_1 остаётся pending review.
- `evidence/`: ровно 1435 путей из X6 `artifact_paths.json` при полном успехе. Среди них RESULT.json, SOURCE_INPUTS.json, REQUIREMENTS_RESULTS.json, test inventory и exit-code records, raw workspace release/test logs, legacy results/logs/traces, resolver/TTL и пять startup cases.

Collector повторно проверяет исходный SHA/tree/D2/source-preservation, 254 raw PASS names и 209 accepted names, isolated фактические stdout, пять startup results/no effects, 35 rows, exit codes, source metadata и все 1434 выходных SHA256. Privacy guard проверяет каждый кандидатный output **до** staging и хеширования. Публикуются только allowlisted regular files внутри output root. Отсутствующий, изменённый или запрещённый output даёт incomplete/nonzero; произвольные scratch файлы не выгружаются. Guard ограничен известными synthetic patterns и не заменяет проверку кода на произвольное преобразованное раскрытие.

При отказе upload выполняется `always()`: доступны безопасно собранные частичные выходы и manifest с failure_class/missing/blocked. Если checkout/setup не дали даже collector, могут отсутствовать артефакты; тогда GHA job logs — свидетельство инфраструктурного отказа. Недостающие журналы и timeout не превращаются в PASS. Не выгружать весь RUNNER_TEMP/dev06-replay вручную.

Главный аудитор сверяет выбранные исходники/контракты, run identity, все критерии и дополнительные независимые пробы, после чего публикует собственное заключение. Даже success этого workflow не закрывает независимый audit_2 DEV-01…06 и не разрешает merge. Main допускается только после DEV06 audit_1 PASS, независимого audit_2 всего объёма и отдельного владельческого разрешения **точного** merge-кандидата.

## Наблюдавшееся состояние

`evidence/qualification/EXISTING_RUNS.json` сохраняет read-only Actions inventory. На момент проверки было четыре доступных run, все DEV-03…05; независимый DEV-06 run не найден. Последний DEV-05/R1 run `46505787263` — отдельное историческое свидетельство и не DEV-06 qualification. Отсутствие найденного run не является продуктовым дефектом или аудиторским вердиктом.
