# CLI

```bash
tgen [--json] [--course c2026] [--filter c2026] <command>
```

## Команды

| Команда | Что делает |
|---|---|
| `tgen doctor` | пути, config, auth, keyring, БД |
| `tgen status [--student NAME]` | место/score/топ-5 из public standings |
| `tgen deadlines [--days N] [--ics]` | дедлайны с course page или ICS |
| `tgen tasks [--contest ID]` | контесты и задачи |
| `tgen auth status` | состояние auth без секретов |
| `tgen auth login --contest ID` | login/password → SID+EJSID в keyring |
| `tgen auth api-key [--contest ID]` | API key в keyring |
| `tgen auth create-api-key --contest ID` | создать API key из SID-сессии |
| `tgen auth logout` | удалить сессии/ключи |
| `tgen submissions [--contest ID]` | live-список посылок ejudge |
| `tgen sync [--contest ID]` | сохранить посылки в SQLite (публичные данные — без auth) |
| `tgen import-v1 [--db PATH]` | импортировать решённые задачи (даты + baseline) из v1 tracker.db |
| `tgen weekly [--json]` | недельный отчёт из SQLite |
| `tgen activity [--days N]` | heatmap-данные + streak из SQLite |
| `tgen streak` | текущий/макс. streak |
| `tgen show RUN_ID [--contest ID] [--source]` | детали посылки |
| `tgen submit FILE --prob-id N --lang ID [--yes]` | dry-run или отправка |
| `tgen config` | показать config |

## Примеры

```bash
tgen status --course c2026 --filter c2026 --student 'Тимофей Вилков'
tgen deadlines --course c2026 --days 30
tgen tasks --contest 25010
tgen auth login --contest 25010
tgen sync --contest 25010
tgen activity --days 30
tgen submit main.cpp --contest 25010 --prob-id 1 --lang 1
tgen submit main.cpp --contest 25010 --prob-id 1 --lang 1 --yes
cat main.cpp | tgen submit - --contest 25010 --prob-id 1 --lang 1 --yes
```

## JSON

`--json` есть у всех команд. Схемы стабильные; поле `ok` присутствует.
Секреты в JSON не выводятся.
