# DEV-05-CORRECTION-R1 — сохранение прежних проверок

Полный набор прежних 198 Rust-тестов берётся из DEV-05 evidence на X₅. Две прежние проверки перемещены после удаления повторного разбора авторизации. Остальные имена сохраняются.

| Прежняя проверка | Проверка на X′ |
| --- | --- |
| installed_release_verifier::time::escaped_tests::strings_escaped_in_valid_signed_authorization_preserve_final_time_check | installed_release_verifier::tests::strings_escaped_in_valid_signed_authorization_preserve_final_time_check через полный путь verified snapshot и финальный контроль authority |
| installed_release_verifier::time::tests::accepted_authorization_is_rechecked_after_io | release_authorization::tests::verified_intervals_recheck_exact_authorization_and_safe_clock и installed_release_verifier::tests::strings_escaped_in_valid_signed_authorization_preserve_final_time_check |

Проверка authorization_size_bound_is_explicit_without_echo_or_special_file_data_open теперь требует успешного точного чтения 65 536, 65 537 и 131 072 байт корректного материала. Отказы для недопустимых типов, несогласованного размера и смены метаданных сохранены. Сценарий CLI auth_large, содержащий только пробелы, сохраняет exit 78. Проверки registry revision теперь учитывают точное представление выше u64 и эквивалентные формы JSON-чисел, сохраняя отказ при несовпадении версии.
