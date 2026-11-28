# Воспроизведение документарных проверок

Проверяемый subject:3564b6bc4273e6098aec05bdac487e7b91ca189b. Python3.12 и jsonschema4.26.0. Проверки не запускают продукт.

`python check_snapshot.py /path/to/subject-checkout /path/to/output` проверяет manifest/tree, запускает два опубликованных валидатора и конечные field/internal vectors. При отсутствии SUBJECT_TREE.json в checkout используется закреплённое evidence/SUBJECT_TREE.json этого аудита. Исходный ZIP/дополнение сверяются дополнительно только если доступны в соседнем upload/. Календарный checker описан в коде; это не полная проверка RFC3339 вне конечных fixtures.

`python check_auth_counterexamples.py /path/to/subject-checkout/docs/d2/v1` воспроизводит противоречия состояния и положительные контроли.

`python check_contract_counterexamples.py /path/to/subject-checkout/docs/d2/v1` выводит конкретные schema/state/storage наблюдения. Вывод отсутствия нормативного mapping основан также на предметном чтении, а не на одном поиске строки.

После изменения subject ожидаемые исходы контрпримеров могут измениться; исправленный пакет требует собственной повторной проверки. Успех этих средств не присваивает независимый PASS всему проекту.
