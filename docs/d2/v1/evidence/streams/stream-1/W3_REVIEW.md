# D2 W3 · Stream 1

Проверены candidate 9dc96ccdf3ce7e74eb894c0a18357edf6d889461, UX 4854aac8928db27c28f319b52611407a65bb47fd и контракты/данные f771fb40b98c79b986659e4ef2fff26c29bc6081. Предмет проверки — архитектурное ownership и материальные параметры candidate. Дочерние задачи в проходе не запускались.

| Finding | Ответ и состояние |
| --- | --- |
| W3-D2-S1-01 · P1 · BotBinding в архитектуре назначен MOD-01, DATA_DICTIONARY назначает MOD-03 | Исправлено в §03: MOD-01 владеет tenant policy, MOD-03 — записью и lifecycle BotBinding. TX-01 остаётся координирующей транзакцией binding/epoch/audit/idempotency/outbox. Отдельная внешняя отправка не включается в SQL commit. |
| W3-D2-S1-02 · P2 · S1 handle 3–24 с начальной буквой конфликтует со schema CR-16 3–32 ASCII letters/digits/underscore | Исправлено в DESIGN_CANDIDATE до 3–32 и разрешённой первой цифры/underscore. Этот формат остаётся PROPOSED. Lowercase normalization, global uniqueness, generation и cooldown сохраняются. |
| W3-D2-S1-03 · P1 · Q-01 candidate требует primary resource, DDL Community не имеет primary_resource_id, уникальности или явной роли привязки | Требуется Stream 3: добавить FK и ограничение ровно одного primary на активное Community либо отдельную typed relation с unique partial key и commit guard. До такого дополнения нельзя считать candidate Q-01 полностью формализованным. |
| W3-D2-S1-04 · P2 · S1 предлагает конкретные retention, MFA/evaluator/freemium параметры, S3 объявляет параметры OPEN и не ссылается на конкретный профиль S1 | В S1 сохранены PROPOSED параметры. Stream 3 следует связать policy/config fields с Q-13/P-R1-01…04/D2-D02 и допустимыми значениями candidate; OPEN относится к утверждению, а синтетические примеры должны иметь одну конкретную конфигурацию. |
| W3-D2-S1-05 · P1 · UX_ACTIONS Setup объединяет project.create и binding.* одинаковыми input/output, но schema project.create принимает собственный typed input | Требуется Stream 2 совместно с 3: заменить групповые списки полей покомандными ссылками на input/result schema. Client selectors не становятся authority. Новую проверку согласованности провести после смены UX mapping. |

Подтверждено совпадение PostgreSQL single-primary candidate, opaque ID <=128, positive versions, независимых CapabilityGrant/AccessGrant, глобального handle key и generation, local commit/outbox/external outcome, UNKNOWN после возможной отправки, restore watermarks и общего Registry policy path. CREATE expected_version=1 принят как wire convention Stream 3 и пояснён в candidate. Замечания к чужим областям остаются OPEN до ответа редактора.

[Архитектура](../../../03_ARCHITECTURE.md) · [Candidate](../../../decisions/DESIGN_CANDIDATE.md) · [Данные S3](https://github.com/Burn2288/Genezis-Platform/blob/f771fb40b98c79b986659e4ef2fff26c29bc6081/docs/d2/v1/09_DATA.md) · [UX mapping S2](https://github.com/Burn2288/Genezis-Platform/blob/4854aac8928db27c28f319b52611407a65bb47fd/docs/d2/v1/UX_ACTIONS.csv)
