# Подключение Antigravity и восстановление контекста

Это восстановление документации, а не разрешение на DEV21 или повторную квалификацию.

1. На этом ПК открыть фактический Git checkout `C:\Users\gorun\Desktop\Genezis_Platform\.dev12-checkout`, а не родительскую папку. Все прежние копии сохранить. Экспорт опубликован в `handover/codex-to-antigravity-2026-12-05`; его точный commit/tree передан владельцу отдельно.
2. Если нужен другой компьютер, клонировать официальный [репозиторий](https://github.com/Burn2288/Genezis-Platform) обычным Git и получить ветку экспорта. Авторизовать новый клиент штатным способом под контролем владельца; не копировать токены, cookies, SSH private keys или private runner directories.
3. Прочитать MASTER_CONTEXT → IMPLEMENTATION_STATE → ENVIRONMENT → SWARM_CONTEXT → LESSONS_LEARNED → NEXT_TASK и актуальный AGENTS.md. Последующее прямое распоряжение владельца имеет приоритет над прежним числом потоков: Antigravity использует Swarm из10 самостоятельных потоков без субагентов у потоков. Исторический AGENTS и задания не переписывать ради экспорта.
4. Прочитать DEV20 HANDOFF, его Source/results и точный audit; для затрагиваемых зависимостей — конкретные handoffs и frozen D2, не весь архив подряд. Различать main, принятую накопленную поставку, tested Source и документы после него.
5. Зафиксировать минимальные read-only факты командами ниже. Не требовать установки всех runtime tools только ради чтения контекста.
6. ROOT нового клиента сообщает владельцу восстановленные base commit/tree, ограничения среды, доступность GitHub и план организации10 потоков. Старые пять Codex-потоков остаются IDLE; их контексты не являются уже работающими Antigravity workers. Реальную конфигурацию/права клиента проверять отдельно, не выдавать предполагаемую функцию за настроенную.
7. Ожидать нового назначения Главного аудитора. DEV21 и инженерные потоки в рамках миграции не запускать.

## Минимальная проверка на этом ПК

PowerShell, из родительской папки; команды ничего не изменяют:

```powershell
$repoPath = 'C:\Users\gorun\Desktop\Genezis_Platform\.dev12-checkout'
git -c safe.directory=C:/Users/gorun/Desktop/Genezis_Platform/.dev12-checkout -C $repoPath status --short --branch
git -c safe.directory=C:/Users/gorun/Desktop/Genezis_Platform/.dev12-checkout -C $repoPath rev-parse HEAD 'HEAD^{tree}'
git -c safe.directory=C:/Users/gorun/Desktop/Genezis_Platform/.dev12-checkout -C $repoPath worktree list
git --version
gh --version
Get-Command rustc,cargo,docker,psql -ErrorAction SilentlyContinue | Select-Object Name,Source
```

Сопоставить export HEAD/tree с публикацией владельцу, а базовый DEV20 — с IMPLEMENTATION_STATE. На новом clone путь и safe.directory отличаются; не добавлять глобальный wildcard safe.directory. При чужих локальных изменениях остановить изменения и описать их; не stash/reset/clean автоматически.

Удалённые refs при наличии сети можно прочитать `git ls-remote origin refs/heads/main refs/heads/handover/codex-to-antigravity-2026-12-05`. Недоступность сети/credentials описать как блокер, не копировать секреты из прежней среды. Не печатать полный config/env или потенциально credential-bearing remote URL.

## Что не является bootstrap

Не запускать cargo build/test, run_functional.py, Core serve, Docker containers/networks, миграции БД, полную историю тестов, новые аудиты или попытки публикации полного trace. Не устанавливать WSL/Docker/Rust и не создавать новые worktrees/ветки реализации без необходимости нового задания. ENVIRONMENT описывает ранее работавший Linux contour; Windows наличие этих инструментов не подтверждено.

Полный trace, DB/MAC/private custody и прочие секретные входы не входят в пакет. Синтетические значения для будущего разрешённого сценария создаются заново в изолированной среде; production credentials и реальные пользовательские данные не нужны.

Ожидаемый результат нового инженера: контекст восстановлен, точная база известна, среда и её пробелы перечислены, DEV21=NOT_STARTED. Текущий экспорт не утверждает, что Antigravity уже настроен.
