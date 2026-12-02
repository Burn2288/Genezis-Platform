# DEV-03 — независимая статическая проверка и сверка доказательств

**CHANGES_REQUIRED_FOR_DEV_03 (source review). Independent Rust replay: BLOCKED.** Это заключение только по DEV-03, не новый этап разработки. Проверка не является PASS или аудитом №2. Продуктовый код не изменён.

## Точный предмет
- База: 71c2a6cd592db5027d84ff147ec9cb209fd3b11c / tree 275ec8e08e88280ab613f9c4545d37aaadb252e1.
- X3: f1f447e984f7f9d8448360ae78949beefdcf1798 / tree c0af642f3ae7962820d6e789afdff40ec1d5685a.
- D3: 0519f28c5b1a9a41b58b4eb0e4b82196293916f6 / tree 3edaeb47782c8151a8063e78873aa8ec5c600a5d.
- Main при чтении: c40fefe4fd4641304b2aeb902df1263f8fd292a0.

## Независимо подтверждено
GitHub compare: база является предком X3, X3 — предком D3. Полные списки Git tree: 2487 файловых записей X3 сохранены по path/mode/type/blob; ровно 46 добавлений D3 совпали с предварительным allowlist плюс HANDOFF.md. D2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f неизменён. Все 2487 имён и размеров в engineering input manifest сопоставлены с tree. SHA256 каждого исходного файла отдельно не пересчитывался. Из существующих файлов базы изменены девять организационных/композиционных файлов, Cargo.lock и contracts manifest входят в этот список; прежний config и release_authorization не менялись.

Все 44 SHA256 опубликованных stdout/stderr проверены по декодированным байтам GitHub base64; совпали. В журнале 130 имён успешно завершённых Rust-тестов, прежние 66 имён присутствуют, обязательные имена DEV-03 присутствуют, в summary нет ненулевого failed. В RESULT записаны 22 совпавших expected/actual exit codes; журнал прежних проб содержит 12 строк; журналы audit86 и UTC106 содержат 86 и 106 matched=true. Это проверка опубликованных инженерных доказательств, не независимое исполнение Rust. Инженер заявляет 151 вектор DEV-02 и 66 вариантов DEV-03.

Независимо проверен положительный P01_initial: фактические байты всех 11 payload/metadata-файлов (не считая release.json), размеры и SHA256; из них и manifest metadata пересчитаны canonical manifest/plan, assets, vendor, phase0. Для плоских ASCII-ключей, малых точных целых и строк этого вектора Python compact sorted JSON даёт те же JCS-байты; не утверждается универсальная независимая реализация JCS. Python cryptography Ed25519 подтвердил опубликованную подпись; оба scope-хеша совпали.
manifest 96008e4769ffee9e3dedc04759e565e4de60f417de073ab28410fb12cb02006f
plan 076877f36530bed1ff6e253a5aad642f8332e49a8370ec2f2ec3e86179c182ba
assets 5fd645cdff20d2b4e2c4705c7802e5a11ea008ed6529f5e99462f6ee4850d06a
vendor f106fb2bfa366aa732be23c7e7681aebd9ff07110f1db5aa885c13a0a51a4037
phase0 1720bc40b35dccd5b1451ba63715687a8e000d56ce50d9a1e7389310307c4ba0
authorization fe6edb26acb1d2614103eff0af61139d3264997ebe52fed9b55db22b4538676b

## DEV03-R1-01 — исключённый из release payload не отсекается layout gate
Норма: frozen BUILD_RUN_CONFIG.md, раздел 2, строка 20: “Exclude fixtures, .env, credentials, node_modules and DB dumps from release.” Задание DEV-03 прямо включает проверку release layout согласно D2. Схема manifest шире этого семантического ограничения.

В X3 contracts/src/release_manifest/mod.rs функция schema_path допускает любую непустую строку после web/ без backslash. Runtime release_integrity/mod.rs valid_path отклоняет пустые/dot/dotdot/control/backslash, а verify_integrity проверяет required subset, membership, type, length, digest. Отдельной проверки явно исключённых .env и node_modules нет. При добавлении соответствующей обычной записи одновременно в snapshot и manifest, правильных размерах и digest, все указанные проверки проходят по анализу потока управления. Assets и migration plan этих вариантов не меняются. Корректная подпись над новым manifest не устраняет несоответствие layout. Это не утверждение о криптографическом обходе или утечке реальных данных.

Два синтетических входа построены из P01_initial по следующему алгоритму: добавить ровно один файл с указанными байтами и типом File, migration_transactional=None, добавить соответствующий manifest.files row и пересортировать rows по пути. Пересчитать canonical manifest SHA256. В authorization P01 заменить authorization_id на указанный ID и release_manifest_sha256 на новый хеш, удалить signature, канонизировать, подписать существующим публичным тестовым ключом генератора DEV-03. Seed label и алгоритм опубликованы в evidence/generate_snapshots.py (строка 16); этот ключ только синтетический. Registry, expected, time, plan, phase0, assets и vendor остаются прежними. Подписи обоих новых payload реально проверены Python.

- AUDIT_R1_ENV: web/.env; base64 U1lOVEhFVElDX09OTFk9MQo=; 17 bytes; SHA256 e778af59e93cb85fa3d27d864f5b2d3f91887d04f3c37a597df41b0905c7836f; manifest 4fefde6baea3cb42541b53aed540ed4a43c1676c0fe574a09b4ad7ff73b0801c; authorization cd0fd22f8742a5479af8bf9f55e2d925387ab8de71b74228ce8e57d7daae7200.
- AUDIT_R1_NODE_MODULES: web/node_modules/example.js; base64 Ly8gU1lOVEhFVElDIE9OTFkK; 18 bytes; SHA256 d31db96f1462867581bfb94d45337e8b17421909300211e2a725fee53f2f3ccb; manifest 71d72a95625c6181a2ad2fae9a9be21d279bea7787f22029cd7f9e6a408c950b; authorization deaaeb2287dc4f876277ba3ced35566b31e16686b732cd308b9cda6ae731c430.
Ожидание D2: отказ обоих integrity и combined verification, даже при действительной синтетической подписи. Предсказание по прочитанному X3: принятие. Фактическое исполнение Rust обоих вариантов NOT_RUN; это статический finding, а не наблюдённый код возврата. 

Исправление: конечный явный gate для однозначных запрещённых layout path categories из действующего контракта, в том числе два указанных случая. Не вводить сканирование содержимого/поиск всех возможных credentials и не переписывать frozen schema. Сохранить принятую интерпретацию vendor-lock и всех прежних тестов; добавить положительные контроли легальных похожих имён. Сохранить всю историю. Инженер должен реально исполнить контрпробы на старом X3, затем на исправленном кандидате с неизменными ожиданиями. Если конкретная категория требует нормативного решения, предъявить точное основание отдельно вместо произвольного расширения запретов. 

## Границы проверки
Доступная локальная среда не содержит Rust/Cargo; git ls-remote не смог разрешить github.com. Поэтому независимая clean locked сборка, исполнение 130 тестов и собственный Rust harness не выполнены, бинарник не хешировался лично. Положительные и отрицательные статические свойства прочитаны, инженерный прогон не подменяет независимую приёмку. Формально подтверждён критерий базы/границ/владения (10%); остальные веса не закрываются полностью этим статическим отчётом. Блок 25% layout открыт по R1-01. История и доказательства DEV-01/R1, DEV-02/R1 не переоткрываются. Отсутствие дополнительных ИИ — сообщение инженера, не независимая телеметрия.

DEV-01.audit_1=PASS; DEV-02.audit_1=PASS; DEV-03.audit_1=CHANGES_REQUIRED; independent_replay=BLOCKED; audit_2=UNASSIGNED; achieved_level=NONE; next_package=NOT_ASSIGNED. Full artifact verifier, OS adapter, build provenance, ELF, actual SQL, permits, startup/readiness и main merge вне назначения. Документация D2 100% принятого объёма; окончательные функции FUNCTIONAL_TEST 0/105. DEV-04 не начинать.
