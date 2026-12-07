---
name: Rust Workspace
description: Правила Rust-кода T-Generation Tracker v2 — workspace, ошибки, async, SQLite, тесты, clippy, фича-флаги, производительность.
---

# Rust Workspace

## 1. Структура

```text
crates/tgen-core/    # lib: модели, API, auth, db, config, stats
crates/tgen-cli/     # bin tgen
crates/tgen-daemon/  # bin/daemon
crates/tgen-tui/     # позже
crates/tgen-gui/     # позже, Tauri
```

- `tgen-core` не знает про CLI/QML/Tauri.
- `tgen-cli` — тонкий слой: clap + вывод + `--json`.
- `tgen-daemon` — IPC, scheduler, notifications.
- Общие типы — только в core.

## 2. Ошибки

- Библиотека: `thiserror`, типизированные enum'ы.
- Бинарь: `anyhow` + контекст.
- Не `unwrap()`/`expect()` в production-путях; в тестах можно.
- Секреты не попадают в `Display`/`Debug`; использовать `secrecy`.

```rust
#[derive(Debug, thiserror::Error)]
pub enum EjudgeError {
    #[error("session expired")]
    SessionExpired,
    #[error("http {status}")]
    Http { status: u16 },
    #[error("parse error: {0}")]
    Parse(String),
}
```

## 3. Async

- `tokio` runtime; не блокировать executor.
- SQLite — в `spawn_blocking` или отдельный поток/actor.
- Все сетевые вызовы — с `timeout`.
- Параллелизм — `Semaphore` (2–4).
- Отмена — `CancellationToken`.
- Не держать `Mutex` через `.await`.

## 4. SQLite

- `rusqlite` с `bundled`.
- WAL, `synchronous=NORMAL`, `busy_timeout`.
- Миграции — версионированные, идемпотентные.
- Транзакции на batch insert.
- Индексы под запросы:
  - `(account_id, contest_id, submitted_at)`
  - `(account_id, first_ac_at)`
  - `(account_id, status)`
- Никаких секретов/исходников в БД, если можно избежать; source кэшировать
  только с явным согласием.

## 5. Конфиг и пути

- `directories` для XDG/macOS/Windows.
- TOML, комментарии сохранять (`toml_edit`).
- Секреты — keyring; в TOML только ссылки/профили.
- `tgen config path`, `tgen doctor`.

## 6. CLI

- `clap` derive; `--json` на всех командах.
- Exit codes: 0 ok, 1 generic, 2 usage, 3 auth, 4 network, 5 not found.
- `--no-color`, `NO_COLOR`, `CLICOLOR`.
- `clap_complete` + `clap_mangen`.
- Не печатать секреты/исходники без флага.

## 7. Тесты

- Unit — рядом с модулем.
- Fixtures — `fixtures/`, sanitized.
- HTTP — `wiremock`/`httpmock`.
- Snapshot — `insta` для JSON/TUI.
- Property — `proptest` для парсеров/имён.
- `cargo nextest`, `cargo llvm-cov`.
- Не тестировать реальную сеть в CI.

## 8. Качество

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo deny check
cargo audit
typos
```

- `#![forbid(unsafe_code)]` в core/cli, если возможно.
- `cargo machete` — неиспользуемые зависимости.
- `cargo sort` — порядок.
- `cargo semver-checks` для публичных API.

## 9. Производительность

- Cold start < 100 мс; cached state < 50 мс.
- Не сериализовать мегабайты в QML; пагинация.
- `serde_json::to_writer` вместо `to_string`, где можно.
- `Arc<str>`/`CompactString` для частых строк.
- Избегать N+1 запросов; batch.
- Бенчмарки — `criterion`.

## 10. Фича-флаги

- `gui` — Tauri.
- `tui` — ratatui.
- `notifications`.
- `keyring`.
- `vendored-sqlite`.
- `unverified-api` — для неподтверждённых endpoint'ов.
- Дефолт — минимальный набор для CLI.

## 11. Git

- Маленькие коммиты, conventional commits.
- Не коммитить `target/`, `.env`, cookies, дампы.
- `cargo fmt` перед коммитом.
- PR: описание, тесты, риски, скриншоты для UI.
