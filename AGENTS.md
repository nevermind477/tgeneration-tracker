# AGENTS.md

Проект: **T-Generation Tracker v2** — Rust-переписывание Omarchy-плагина.
План: `.opencode/plan/tgen-v2.md` (глобальный) и `docs/adr/0001-architecture.md`.

## Обязательные правила

- Rust 2024, workspace `crates/tgen-*`.
- Никакого Python в v2.
- Секреты — keyring/env; не в БД, не в логах, не в git.
- Капчу не обходить; только свой аккаунт.
- QML — тонкий клиент к `tgen-daemon` по NDJSON; никакой сети в QML.
- Публичные JSON-контракты версионировать; CLI всегда `--json`.
- Не выдумывать поля API: `UNVERIFIED` + feature flag + TODO.
- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.
- Не делать commit/push без разрешения.

## Документация

- `docs/legacy-audit.md`
- `docs/adr/0001-architecture.md`
- `docs/protocol/ejudge.md`
- `docs/protocol/algocourses.md`

## Агенты

- `tgen-architect` — план/ADR/протоколы.
- `tgen-rust` — core/CLI/daemon.
- `tgen-ejudge` — ejudge/algocourses research (только docs/fixtures).
- `tgen-omarchy` — QML/тема.
- `tgen-nvim` — Neovim/Vim.
- `tgen-release` — упаковка/CI.
- `tgen-reviewer` — read-only review.
- `tgen-docs` — README/docs.

## Скилы

`ejudge-protocol`, `algocourses-api`, `omarchy-qml`, `rust-workspace`,
`secure-auth`. Загружать перед соответствующей работой.

## Быстрые команды

```bash
cargo check --workspace
cargo test --workspace
cargo run -p tgen-cli -- doctor
cargo run -p tgen-cli -- status --course c2026 --filter c2026
cargo run -p tgen-cli -- deadlines --course c2026 --days 30
cargo run -p tgen-cli -- daemon ensure
```
