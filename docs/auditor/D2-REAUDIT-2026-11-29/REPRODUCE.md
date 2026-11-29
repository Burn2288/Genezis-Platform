# Как воспроизведён независимый аудит

## Предмет и границы

Принятый delivery: `5d1c3262e936c5a2bb3f8cdb1743cee099103842`. Source X2: `3526a68cbd9c2b83ef27125fd4b48d080ed3c950`. Документарные Python-валидаторы выполнялись в среде аудитора; продукт не собирался, внешние операции не вызывались. Проверенная рабочая копия оставалась чистой.

Сохранены точные скрипты аудиторского запуска: [проверка целостности](checks/check_independent_integrity.py) и [запуск плана](checks/run_plan.py). Они содержат абсолютные пути конкретного аудиторского workspace как запись фактически выполненной процедуры. Для повторения на другой машине меняются только REPO/WORK/ROOT/OUT; SHA и план сохраняются. Это вспомогательные аудиторские скрипты, не реализация проекта.

## Checkout и история

Нужен разрешённый read-only checkout delivery, source и версий, на которые ссылаются проверки. В использованном checkout дополнительно получены:

```text
3526a68cbd9c2b83ef27125fd4b48d080ed3c950
fdaed342252a3ea2b382304b9e1ba84c1c9fbb54
8f3383b0923dab5f3686fc6efc6fde6314467dac
ea3167e7b4751532341fb3df81c72e1861ae2130
8f8a08cf593b5a858bf1b907b5c8930bc57c5a71
64daa4a8ed9c5bb80f74681c426bc3b0b0d2bb2a
cd4096ba08bf4c8bb325a7682feb438eb55160f8
b32429d07bd99ed9bd5a1184bd885f2258651f5c
```

Цепочку родителей delivery углубили до доступного source. `git merge-base --is-ancestor SOURCE DELIVERY` завершился с кодом 0. Первый отказ этого условия при depth=1 отражал неполный локальный граф, а не изменение исходников.

Собственная integrity-проверка читает `baseline-tree.json` — JSON Git tree `8280c72bb01bc7b4378624dd9a9712b843d2f77c` с recursive=true. Получен через GitHub API. Эквивалентно можно сформировать массив tree из `git ls-tree -r -z` того же дерева: поля path, mode, type, sha. Проверяются все 580 blob entries.

## Снимок X2 и 11 шагов

Source-contained composer запускается из Git checkout:

```bash
python docs/d2/v2/evidence/stream-5/checks/compose_document_sources.py \
  --source root=3526a68cbd9c2b83ef27125fd4b48d080ed3c950 \
  --output /absolute/path/to/empty-source-snapshot
```

Созданы 1 239 source-файлов и SOURCE_MANIFEST.json. Метка root принадлежит аудиторскому запуску; её metadata меняет хеш composer-манифеста относительно инженерной метки, но не raw bytes исходных файлов. Совпадение входов доказывается отдельно. Хеш аудиторского SOURCE_MANIFEST.json: `96275b0da0bc4fa69b15e5d0d5a2a27ebfb793b2d0d060bae890fe2e326dc303`.

Использован план `evidence/stream-5/RESUME_01_FINAL_CHECK_PLAN.json` из X2, SHA-256 `22067d2fe0ea6473409bd6a9efb25240edc6acf22a694c74c2388fe7baf84d4e`. Параметры `{R}/{X}/{O}/{T}` разрешаются в source snapshot, X2 и отдельный выходной каталог. Scripts берутся из X2. Рабочий каталог — Git checkout с нужной историей. Запущены все 11 записанных шагов, результаты — в [INDEPENDENT_PLAN_REPLAY.json](evidence/INDEPENDENT_PLAN_REPLAY.json). Обычные subprocesses запускались максимум по три; ИИ-агенты не использовались.

Среда: Python 3.12.14; jsonschema 4.26.0; referencing 0.37.0; attrs 26.1.0; rpds-py 2026.6.3; idna 3.18. Полная строка Python/platform и точные команды сохранены в журнале. Это собственная среда аудитора; её полная побайтовая идентичность среде инженера не заявляется.

## Delivery, ссылки и применимость

На delivery отдельно выполнены source-contained `check_delivery_manifest.py`, `check_document_links.py`, `check_delivery_applicability.py` и `project_final_delivery_checks.py --verify`.

Входной guard inventory восстановлен из опубликованного `RESUME_01_FINAL_USED_INPUTS.json`: массив `git_inputs.source.inputs` преобразован без перестановки в path/sha256 внутри единственного check с id `S5_FINAL_ELEVEN_STEPS_FROZEN_SOURCE_SELECTION`. Поле external_dependencies перенесено из опубликованного `RESUME_01_FINAL_APPLICABILITY.json`. Сериализация `ensure_ascii=False, indent=2` и завершающий LF. Полученный SHA-256 `4b0400cf9d69e8126a0767491354442b3a1974451c59b9d4eacd706691b7370a` совпал с инженерным input_inventory_sha256.

Применимость проверена с точными параметрами:

```bash
python docs/d2/v2/evidence/chief/check_delivery_applicability.py \
  --repo . \
  --source-sha 3526a68cbd9c2b83ef27125fd4b48d080ed3c950 \
  --delivery-sha 5d1c3262e936c5a2bb3f8cdb1743cee099103842 \
  --report-paths docs/d2/v2/evidence/chief/RESUME_01_DELIVERY_POLICY.json \
  --inputs /absolute/path/to/FROZEN_GUARD_INVENTORY.json \
  --output /absolute/path/to/REPLAY_DELIVERY_APPLICABILITY.json
```

Итог: все 979 входов совпали; вне 12 разрешённых отчётных путей Git entries неизменны. Публичные outputs не попали в потребляемые inputs. После этого projection checker получил новые результаты packaging, links и guard, точный policy/source/delivery и пути уже опубликованных final packaging/applicability. В режиме `--verify` он подтвердил `matched=true` без переписывания документов.

Компактная запись исходов, ограничений и SHA-256 полных локальных outputs: [PACKAGING_REPLAY.json](evidence/PACKAGING_REPLAY.json). Полные нормативные инвентари и правила уже входят в принятый delivery; их не дублируем новым объёмным отчётом. Содержательная приёмка отдельно изложена в AUDIT_REPORT.md и матрицах: механическое воспроизведение не заменяет её.
