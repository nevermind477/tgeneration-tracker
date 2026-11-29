# Архитектура T-Generation Tracker

## Общая схема

Плагин разделён на два слоя:
1. **UI и интеграция в Omarchy Shell (`src/qml/`)** — QML-компоненты на базе `qs.Ui` и `qs.Commons`, автоматически подстраивающиеся под активную тему Omarchy (`colors.toml`, `shell.toml`, `Style.cornerRadius`, `Style.duration`).
2. **Backend на Python (`src/backend/`)** — запускается асинхронно из QML через `Quickshell.Io.Process` с флагом `python3 -B` (без записи `__pycache__` в папку плагина, чтобы не вызывать лишние hot-reload).

## Источник данных AlgoCourses

Основной источник — публичный JSON API платформы:
- `GET https://algocourses.ru/api/standings/{course_id}/{filter_tag}`
- Обнаружение параллелей — `https://algocourses.ru/pages/algo2026` и `https://algocourses.ru/` (с fallback-списком).
- Метаданные контестов (дата занятия, дедлайн) — `https://algocourses.ru/courses/{course_id}`.

Публичный API не содержит временных меток отдельных посылок (они доступны только внутри авторизованного `ejudge.algocourses.ru`). Поэтому при первом запуске текущие решённые задачи фиксируются как базовый снимок (`is_baseline = 1`) без выдуманных дат, а достоверная история по дням и Win Streak начинают собираться с даты установки и привязываются к локальному часовому поясу.

## Хранилище данных (XDG)

Данные хранятся вне директории плагина, поэтому переживают обновления и переустановку:
- Настройки: `~/.config/tgeneration-tracker/config.json`
- База SQLite (кэш таблиц, снимки рейтинга, уникальные решённые задачи, события отправок): `~/.local/share/tgeneration-tracker/tracker.db`
- Блокировка одновременных сетевых запросов: `~/.local/share/tgeneration-tracker/fetch_*.lock`
