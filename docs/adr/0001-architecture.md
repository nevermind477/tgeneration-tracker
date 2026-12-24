# ADR 0001 — архитектура T-Generation Tracker v2

- Статус: accepted
- Дата: 2026-12-08
- Контекст: v1 — QML + Python stdlib, работает только поповер.

## Решение

Строим Rust-workspace:

```text
crates/tgen-core/    # lib: модели, API, auth, db, config, stats
crates/tgen-cli/     # bin `tgen`
crates/tgen-daemon/  # IPC, scheduler, notifications
crates/tgen-tui/     # позже
crates/tgen-gui/     # позже, Tauri 2 + Svelte 5
```

QML-виджет — тонкий клиент к `tgen-daemon` по NDJSON over Unix socket
(Linux/macOS) или named pipe (Windows). CLI умеет работать standalone
(`--no-daemon`) для SSH/CI.

## Контекст и силы

- Нужна скорость: нет Python, нет 2.3 МБ JSON на каждое действие.
- Нужна кроссплатформенность: Linux, macOS, Windows.
- Нужны auth, runs, source, тесты и submit — публичный API этого не даёт.
- Нужен Omarchy-стиль и нативный бар-виджет.
- Один разработчик + AI-агенты → минимальные зависимости и чёткие границы.

## Рассмотренные варианты

### A. Оставить Python, починить QML

Плюсы: быстро.
Минусы: не решает кросс-платформенность, auth, производительность.
Отклонено.

### B. Один Rust-бинарь, QML запускает его на каждый запрос

Плюсы: просто.
Минусы: остаётся process-per-action, нет фонового sync/уведомлений.
Отклонено.

### C. Rust daemon + CLI + QML (выбрано)

Плюсы: один долгоживущий процесс, общий кэш, фоновый sync, IPC,
кроссплатформенность, тестируемость.
Минусы: сложнее lifecycle, нужен bootstrap бинаря.

### D. Tauri-only GUI

Плюсы: один UI для всех ОС.
Минусы: не даёт нативный Omarchy bar-widget, тяжелее для CLI/SSH.
Отклонено как единственный вариант; Tauri — Phase 5.

## Последствия

### Плюсы

- QML не знает про сеть/секреты.
- Компактный state, пагинация, lazy-загрузка вкладок.
- Фоновый sync и уведомления.
- CLI/TUI/редакторы используют один core.
- Тесты на mock-сервере без QML.

### Минусы / риски

- Демон нужно ставить, обновлять и останавливать.
- Нужен bootstrap pinned-бинаря с sha256.
- Нужен протокол версионирования IPC.
- Больше кода, чем у v1.

## IPC

- Транспорт: UDS `$XDG_RUNTIME_DIR/tgen/daemon.sock`; Windows named pipe.
- NDJSON, UTF-8, один объект на строку.
- `hello` → `state`; команды `refresh`, `query`, `submit`, `settings`,
  `shutdown`, `ping`.
- `v: 1`; неизвестная версия → ошибка, не падать.
- Backpressure: лимит очереди, таймауты, пагинация.
- QML переподключается с backoff.

## Auth

Приоритет:

1. ejudge API key (`Authorization: Bearer AQAA...`).
2. ejudge login/password → SID.
3. Импорт cookies.
4. Anonymous.

Секреты — keyring; fallback 0600 только с `--insecure-store`.
Капча algocourses не обходится; WebView — только в Tauri.

## Данные

- SQLite WAL, `rusqlite` bundled.
- Таблицы: accounts, courses, contests, problems, runs, run_tests,
  solved_tasks, snapshots, standings_cache, course_cache, deadlines,
  sync_state, meta.
- История/heatmap — по ejudge `run_time`; без auth — дата первого наблюдения из публичной таблицы; baseline — без выдуманных дат.

## QML

- BarWidget, TrackerPanel, Dashboard, Settings.
- `qs.Commons`/`qs.Ui`, `Style`, `Commons.Color`.
- Никаких Python/HTTP.
- Никаких `polish()` loop: `RowLayout`/`ColumnLayout`, `ListView`.
- Bootstrap: `~/.local/share/tgen/bin/tgen`, sha256, лог в runtime.

## Релизы

- Omarchy: `omarchy plugin add` + pinned binary.
- Linux: dist shell, AUR, Nix, deb/rpm.
- macOS: Homebrew.
- Windows: MSI, Scoop, WinGet.
- Позже: Tauri bundles.

## Когда пересмотреть

- Если ejudge закроет JSON API → HTML fallback / feature flag.
- Если Quickshell изменит API → адаптер и pin версии.
- Если демон окажется слишком сложным → standalone CLI + QML polling
  (крайний fallback, не рекомендуется).
