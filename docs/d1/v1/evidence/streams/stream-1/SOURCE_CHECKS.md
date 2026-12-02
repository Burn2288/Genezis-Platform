# S1-01 и S1-02. Сверка входов

Объект проверки — публичный Git commit `a8b1f89bfbce7140a2756491eb2502afc7f1e106`, каталог `docs/auditor/D1-2026-11-27`. Читатель — Stream 1. Назначение входов указано в [реестре](../../../01_SOURCE_REGISTER.md).

| Файл | Класс | Байты | SHA-256 | Сверка |
| --- | --- | ---: | --- | --- |
| CHIEF_ENGINEER_PROMPT.txt | Задание | 61500 | `f27ec8f78327f4f481cecd12b2e3b002af1b077c6f1dcd084ba37cd04aca5914` | Прочитан, совпал |
| INPUT_MANIFEST.json | Манифест входов | 1832 | `d02a3f3bdb16ea17793d48fc8034e5edc3800b56ece7261326c8412257d7d3b6` | Прочитан, совпал |
| PREPARATION_CHECKS.md | Отчёт о подготовке | 5280 | `3b89906f22ce610d3692dc8291c538250fbcd7e5f22a174361880e33d1c0aa3a` | Прочитан, совпал |
| PRODUCT_BRIEF_AND_SOURCE_ALIGNMENT.md | Нормализация U/Q и проектный brief | 36454 | `0778e04ad984357d743a72f3630f39cd76bd8b76379a2ab95c468987d38b1f45` | Прочитан, совпал |
| README.md | Навигация | 6002 | `3923baed8fdf6c8b0ed87cab9c6804e90ed8d63ea8e4ea20051bc3197455286c` | Прочитан, совпал |
| SOURCE_REGISTER.md | Карта и статусы исторических источников | 18225 | `7acc486ff247b1891b450daaa67c2a41ae19d529451696720aec25e336abe7ec` | Прочитан, совпал |
| TELEGRAM_AND_MARKET_RESEARCH.md | Внешние контракты и рыночная сводка | 23964 | `6e424aba20ac62ffdba86146dcaae0dd1261bcaf208f26d28f1032bdd27e88c2` | Прочитан, совпал |
| PACK_MANIFEST.json | Манифест пакета | 2007 | `4c30b9b44ae24fa70c1e047fa8e3f7a076af319969d81d490ddd20cc2177c81d` | Прочитан, хеш вычислен отдельно |

`git ls-tree` показал точный состав каталога, включая файл манифеста. Байты получены через `git show <commit>:<file>`, а Git blob SHA через `git rev-parse <commit>:<file>`. Python разобрал оба JSON и сравнил размеры, SHA-256 и Git blob SHA всех семи записей. `git ls-remote origin HEAD refs/heads/main` подтвердил актуальный main на момент сверки, `git ls-tree` закрепил его содержимое.

Поиск в предоставленных облачных каталогах не обнаружил вложений. Ожидаемые имена, размеры и хеши обоих оригиналов взяты из опубликованного INPUT_MANIFEST.json. Это **MISSING_EVIDENCE** для оригиналов и их файлового покрытия. Исторический приватный checkout и первичные проверки исполнения отсутствуют среди доступных материалов. Поздние ссылки по версии архива идут отдельным набором, также **MISSING_EVIDENCE**. При повторном проходе облачный поток прочитал оба входа по точным GitHub SHA. Главный инженер подтвердил хеши оригиналов и payload в разрешённом локальном контуре. Проверка старого checkout, поздних PR и live traces остаётся открытой. [Проверенная производная](https://github.com/Burn2288/Genezis-Platform/blob/878e5387c223a69f3a960567ba8e2c99d4f19be3/docs/d1/v1/02_BASELINE_AND_DECISIONS.md) · [Общий каркас](https://github.com/Burn2288/Genezis-Platform/blob/7ace5dcfc7a42fafc373ac0b005ef4aa4250a940/docs/d1/v1/COORDINATION_BASELINE.md)
