# S4 — DEV06 correction R1 applicability

**OWN_SCOPE_COMPLETE · NOT_AUDIT2_VERDICT.** Только Git/source-hash проверка; продуктовые тесты повторно не запускались.

Исходный X6 `ec2534650b3b61b9c6fa7c281153ac7987bee980` сохранён. X6′ `c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c`, tree `cf917526c19ab5d30511f0b0923b73cab6dfeb69`. Evidence S3 `02559dbfb45b78342733adca0c5a55ffe9fda618`. Исторический M `4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d` не меняется.

## Проверенная граница

Полный recursive Git inventory: 6871 запись; 6870 полностью равны по path/mode/type/blob. Единственное изменение — `crates/runtime/src/secret_resolver/linux/tests.rs`. Все байты вне функции `exact_service_custody_and_metadata_policy` равны. Родительский `linux.rs` неизменен и подключает файл через `#[cfg(test)] mod tests;`. Production, Cargo manifest/lock/toolchain, apps, contracts и вся frozen D2 побайтово сохранены. Следовательно canonical contracts, schemas, fixtures и checker inputs X6 также сохранены, кроме явно названного теста. Это доказывается полной разностью деревьев, а не только списком выбранных файлов.

Изменение убирает зависимость отрицательной проверки `same` от случайного изменения timestamps после создания файла. Тест явно устанавливает режим 0700, проверяет положительное `same` без изменения, меняет режим на 0750, проверяет фактическое изменение mode и отрицательное `same`, затем возвращает 0700. Production helper `same` и custody policy не меняются. Исполнение исправленного теста относится к S3 evidence; S4 здесь проверил diff, а не повторял его прогоны.

## Применимость прежнего evidence

- S4 commit `95b551746eb85dbb8dc76f8af3d4a9b998886285`: прежние 332/332 production-only внешних проб применимы к X6′ по идентичным входам. Все 12 declared source hashes подтверждены на X6 и X6′. Старый runner намеренно закрепляет X6 и исторический M; его отчёт не переписан как новый запуск X6′.
- S1 commit `080d71bf04665c6d7f7cb51b309f1fa01aca3926`: source/contract review сохраняется для одинаковых входов. INPUT_HASHES и CROSS_REVIEW_RELEASE проверены по объявленным SHA256. Workflow qualification и его collect_outputs.py существуют только в историческом M; они отдельно отмечены HISTORICAL_M_ONLY_NOT_X6PRIME_INPUT, его старый CI verdict не переносится на X6′.
- S2 commit `b9e902fe88289b7c63d67c654028f7ecc20bc3ee`: bounded production checks, external probe и snapshot cell inputs сохраняются. Все declared reviewed source hashes равны. `crates/runtime` tree hash изменился из-за test-only файла: полное равенство этого subtree не заявляется. Contracts/Cargo/D2 input objects равны. Старый результат изменённого теста не переносится; требуется новый qualification R1.

Машинный proof содержит pinned evidence SHA256, проверенные пути, старый/новый hash изменённого файла, inventory digest и различие runtime subtree. Воспроизведение: `python docs/development/DEV-05-06-CLOSURE/evidence/audit-execution/stream4/correction-r1/verify_applicability.py` из checkout с доступными pinned Git objects. Скрипт выполняет только чтение Git и запись своего proof; cargo, тесты, сеть и candidate binaries не запускает.

## Ограничения и передача Chief

Сохраняются все прежние authorship/coverage ограничения S1/S2/S4. Это применимость доказательств, не full qualification X6′, не audit2 PASS, не приёмка M′. Сведения S3 о 30/30 targeted и 12/12 resolver принадлежат его закреплённому evidence и не выдаются за исполнения S4. Главному инженеру остаются полная qualification R1, handoff и последующее определение M′. PR не обновлялся; main, D2 и исторические source/M не менялись.
