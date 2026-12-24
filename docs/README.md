# Документация T-Generation Tracker v2

- [План v2](../../.opencode/plan/tgen-v2.md)
- [Legacy audit](legacy-audit.md)
- [ADR 0001 — архитектура](adr/0001-architecture.md)
- [Ejudge protocol](protocol/ejudge.md)
- [Algocourses protocol](protocol/algocourses.md)
- [Авторизация](auth.md)
- [CLI](cli.md)
- [Omarchy UI v2](ui/omarchy-integration.md)
- [Desktop GUI](ui/desktop-gui.md)
- [Neovim](../integrations/nvim/README.md)
- [Vim](../integrations/vim/README.md)
- [Упаковка](../packaging/README.md)

## Для агентов

- `.opencode/agents/` — роли: architect, rust, ejudge, omarchy, nvim, release,
  reviewer, docs.
- `.opencode/skills/` — `ejudge-protocol`, `omarchy-qml`, `algocourses-api`,
  `rust-workspace`, `secure-auth`.

## Быстрые команды

```bash
cargo check --workspace
cargo test --workspace
cargo run -p tgen-cli -- doctor
cargo run -p tgen-cli -- status --course c2026 --filter c2026
cargo run -p tgen-cli -- deadlines --course c2026 --days 30
cargo run -p tgen-cli -- auth status
cargo run -p tgen-cli -- sync --contest 25010
cargo run -p tgen-cli -- activity --days 30
cargo run -p tgen-cli -- daemon ensure
cargo run -p tgen-daemon -- status
```
