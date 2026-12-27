"""Read-only review of missing R4 references. Run with Python 3 from any directory."""
import csv
import hashlib
import io
import argparse
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--gallery", type=Path, help="Папка PNG R4 390 px. Учитывать только полные пары.")
gallery = parser.parse_args().gallery

source = Path(__file__).resolve().parents[3] / "docs/development/FT-UX-CORRECTION-R4/GENEZIS-R4-MAP.csv"
data = source.read_bytes().replace(b"\r\n", b"\n")
# Bind the reviewed IDs to the exact routes, handlers and results. Never reuse
# a reference for a renamed or redirected feature without another review.
if hashlib.sha256(data).hexdigest() != "783d0aae29baad31ca84c5246e9814c59f4c33239d9668f76365c37c3f0f3829":
    raise ValueError("Карта изменилась. Сверьте маршруты и обработчики заново.")
rows = list(csv.DictReader(io.StringIO(data.decode("utf-8-sig")), delimiter=";"))
wired = [r for r in rows if r["Новая интеграция"] == "WIRED"]
missing = {r["ID"][2:]: r for r in wired if not r["Экраны обзора R4"].strip()}
assert len(wired) == 390 and len(missing) == 94

# Anchors in e2e/r4_s*.py describe what the picture actually shows.
# The picture alone does not establish the result of a write.
frames = {}
behaviors = {}


def group(table, ids, reason):
    for key in ids.split():
        assert key in missing and key not in frames and key not in behaviors, key
        table[key] = reason


group(frames, "02.05 02.06 02.09", "011 · S2 раскрывает «Все показатели» с данными overview")
group(frames, "02.08 02.12", "009 · S2 после ответа overview показаны счётчик обращений и период")
group(frames, "03.05 03.07", "046 · S2 открывает найденного кандидата и проверяет статус учётной записи")
group(frames, "04.04", "061 · S2 открывает Club с владельцем и ресурсами")
group(frames, "06.13", "084 · S2 открывает «Проверка» и ждёт историю переписки")
group(frames, "07.06", "101 · S2 вводит допустимые лимиты перед сохранением")
group(frames, "08.15", "092 · S2 открывает карточку события со ссылками на автора и получателя")
group(frames, "09.04", "097 · S2 открывает основную информацию с языком и предпросмотром запуска")
group(frames, "09.07", "096-allowlist · S2 вводит два разных ID после проверки дубликата")
group(frames, "16.11 16.12", "150 · S4 продолжает анкету и вводит уточнение для варианта «Другое»")
group(frames, "19.08", "226 · S5 открывает lift-confirm после ввода основания")
group(frames, "19.13", "205 · S4 выбирает REDUCE и вводит основание в очереди")
group(frames, "20.13", "235 · Секция истории срабатываний, пустая выборка. Ручные проверки учитываются отдельно.")
group(frames, "21.05", "210 · S5 проверяет варианты ссылок после выбора шаблона spam")
group(frames, "22.02", "184 · S4 вводит «Читат» и ждёт строку участника")
group(frames, "22.10", "185-history · S4 открывает историю заявок из карточки")
group(frames, "23.09", "152 · S4 подтверждает удаление и проверяет отсутствие submitted-source")
# 206 shows only a load error. The manual review at 235 does not establish a false-positive review.

group(behaviors, "01.01 01.05", "Обработка команды и автоматическая авторизация")
group(behaviors, "03.17 05.04 05.05 05.06 06.05 06.12", "S2 выполняет действие в существующей форме на синтетических ответах")
group(behaviors, "05.10", "Ограничение делегирования полномочий")
group(behaviors, "07.10 16.04 16.13 21.10", "Проверка лимита или валидация ввода")
group(behaviors, "08.04 08.05 08.07 08.08 08.09 08.10 08.11", "Варианты фильтра общего журнала, 093 показывает другую категорию")
group(behaviors, "10.12 11.06 12.09", "Переход, выбор контекста или обновление данных")
group(behaviors, "15.10 15.12 20.12", "Обработка очереди или срока")
group(behaviors, "16.16 18.07 18.08 18.09 21.12 21.14", "Сохранение или смена состояния в существующем редакторе")
group(behaviors, "24.09 24.16 26.06 26.09 26.17 26.21 27.04 27.09", "Команда в текущем представлении")
# Route 19.12 starts at own restrictions. Frame 198 starts at a new ticket.
# Do not infer one from the other.
if gallery:
    if not gallery.is_dir():
        parser.error("Папка галереи не найдена")
    for key, reason in list(frames.items()):
        number = reason.split()[0]
        pair = [gallery / f"{number}{suffix}.png" for suffix in ("", "-full")]
        if not all(path.is_file() and path.stat().st_size for path in pair):
            del frames[key]
else:
    print("Проверены ссылки по сценариям. Для сверки наличия файлов укажите --gallery.")
groups = [
    ("Есть конкретный кадр", frames),
    ("Поведение без отдельного экрана", behaviors),
    ("Нет доказательства", {k: "Нет подтверждённого соответствия кадру" for k in missing.keys() - frames.keys() - behaviors.keys()}),
]
print("R4 · WIRED 390 · заполнено 296 · пусто 94. Сверка сценариев, без изменения статусов.")
groups[-1][1]["20.15"] = "235 показывает ручную проверку, а не пересмотр ложного срабатывания"
groups[-1][1]["24.14"] = "206 показывает ошибку загрузки, доступность поддержки не установлена"
for title, items in groups:
    print(f"\n{title} ({len(items)})")
    for key in sorted(items):
        row = missing[key]
        print(row["ID"], row["Функция"], row["Путь R4 / варианты входа"], items[key], sep=" | ")
