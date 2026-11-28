# Проверка документальных примеров

Проверены четыре JSON Schema 2020-12 через Python jsonschema 4.26.0. Для X-01…X-12 все 12 request, 12 result, 12 error и 12 event соответствуют схемам fixtures. Все 12 вариантов request.expectedVersion=0 отклонены. Проверка выполнена на текстовых JSON без вызова обработчиков. Semantic-negative ожидаемые отказы остаются NOT_RUN.

Схемы candidate-*.schema.json описывают только поверхность синтетического набора Stream 5. Авторитетные DTO, события, canonical schema IDs и семантика их раскрытия принадлежат Stream 3. При интеграции fixtures должны пройти канонические схемы, а локальные schema IDs стать ссылками или быть удалены после сохранения проверки. Дочерние operation IDs и пределы в этих fixtures имеют статус PROPOSED до согласования, включая внутренний restore surface. Ожидаемый ответ сам по себе не является свидетельством фактического исхода.

Поле timestampUtc в JSON задаёт синтетические часы сценария. Время этой документальной проверки регистрируется отдельно в общем манифесте потока. В каждом fixture client selectors лишь указывают цель, trustedContext задан как серверное предусловие. Сырые credentials и пользовательские данные отсутствуют.

Дополнительно проверена candidate-entity.schema.json: HandleReservation valid принят; generation=0 отклонён. OwnerRef — синтетический защищённый reference, не поле публичной availability. Для каждого semantic-negative exactFixturePatch задаёт конкретные изменения серверных предусловий; эти бизнес-отказы не запускались. Restore — внутренняя процедура INTERNAL.restoreReconcile.v1, CR-17 остаётся Registry.
