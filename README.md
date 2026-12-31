# T-Generation Tracker v2

> [!IMPORTANT]
> **Проект закрыт и больше не поддерживается.**
> Почти весь функционал перенесён на сайт T-Generation (algocourses.ru), поэтому отдельная утилита больше не нужна. Репозиторий переведён в архив; установка, обновление и поддержка прекращены.
>
> **Project closed / archived.** Most functionality now lives on the T-Generation website, so this standalone tracker is no longer needed.


Rust-трекер для **Omarchy 4 / Quickshell**: место и баллы в параллели,
дедлайны, история посылок, streak и activity heatmap по данным
[algocourses.ru](https://algocourses.ru) и ejudge.

**ID плагина:** `community.tgeneration-tracker`
**Ветка:** `v2-rust` (v1 остаётся в `main`)

## Что уже работает

- Публичный рейтинг: место, баллы, топ, контесты, задачи.
- Дедлайны с `/courses/{course}` и напоминания (CLI/daemon).
- Ejudge auth: API key, login/password → SID+EJSID, keyring.
- Синхронизация посылок в SQLite: `tgen sync`.
- Streak и activity по реальному `run_time`, локальные даты.
- Отправка решений из терминала/stdin, dry-run по умолчанию.
- Тонкий Omarchy QML v2: bar, popover, expanded dashboard.
- Rust daemon + NDJSON socket. **Без Python.**
- Уведомления о дедлайнах (24ч/3ч/30м) через daemon.

## Требования

- Omarchy 4 / Quickshell 0.3 (x86_64 или aarch64).
- Rust stable (если ставишь из исходников) или готовый бинарь.
- Secret Service (gnome-keyring/KWallet) для keyring — опционально.
- ejudge-аккаунт — только для истории посылок и отправки.
- `git`, `jq` (стандартные зависимости Omarchy plugin CLI).

Никакого `sudo`/`pkexec` не требуется.

## Установка

### Omarchy plugin

```bash
git clone https://github.com/nevermind477/tgeneration-tracker.git
cd tgeneration-tracker
git checkout v2-rust
./install.sh --section right --yes
```

`install.sh` собирает `tgen`/`tgen-daemon` в `~/.local/share/tgen/bin`,
проверяет manifest и включает виджет.

Если ставишь через `omarchy plugin add`, после клонирования выполни
bootstrap вручную:

```bash
cd ~/.config/omarchy/plugins/community.tgeneration-tracker
./scripts/bootstrap.sh
```

### CLI из исходников

```bash
cargo install --locked --path crates/tgen-cli
```

Или собери локально:

```bash
./scripts/bootstrap.sh
export PATH="$HOME/.local/share/tgen/bin:$PATH"
```

Arch: `yay -S tgen-git` · Nix: `nix run github:nevermind477/tgeneration-tracker#tgen`.
macOS/Linux: `curl -LsSf .../tgen-cli-installer.sh | sh` · Windows: `irm .../tgen-cli-installer.ps1 | iex`.
Остальные способы — в `packaging/README.md`.

## Быстрый старт

```bash
tgen doctor
tgen status --course c2026 --filter c2026 --student 'Тимофей Вилков'
tgen deadlines --course c2026 --days 30
tgen deadlines --course c2026 --ics > deadlines.ics
tgen weekly
tgen tasks --contest 25010

tgen auth login --contest 25010          # SID+EJSID в keyring
tgen sync --contest 25010                # посылки → SQLite
tgen import-v1                           # история дат и baseline из v1 SQLite
tgen activity --days 30
tgen streak

tgen submit main.cpp --contest 25010 --prob-id 1 --lang 1        # dry-run
tgen submit main.cpp --contest 25010 --prob-id 1 --lang 1 --yes  # отправка
```

API key вместо пароля:

```bash
tgen auth api-key
# или создать автоматически из SID-сессии:
tgen auth create-api-key --contest 25010 --duration 30d
```

## Omarchy UI

После установки:

```bash
tgen daemon ensure
omarchy-shell shell rescanPlugins
```

В баре — shield/T, tooltip с местом/баллами/streak/дедлайном.
ЛКМ — popover, ПКМ — expanded, средняя кнопка — refresh.
Вкладка «Аккаунт» — вход в ejudge через daemon; после входа `tgen sync`
подтягивает реальные даты посылок для стрика и календаря.

## Desktop GUI

Tauri 2 + Svelte 5, тот же `tgen`/core, тема Omarchy:

```bash
./scripts/build-gui.sh
./target/debug/tgen-gui
```

Подробнее — [docs/ui/desktop-gui.md](docs/ui/desktop-gui.md).
Во вкладке «Аккаунт» можно войти через логин/пароль или API key; сессия
сохраняется в OS keyring.

## Редакторы

- Neovim: `integrations/nvim` — `:TgenStatus`, `:TgenDeadlines`, `:TgenTasks`, `:TgenSubmit`, `:TgenWatch`.
- Vim: `integrations/vim` — `:TgenStatus`, `:TgenDeadlines`, `:TgenSubmit`.

## Документация

- [docs/README.md](docs/README.md)
- [Архитектура](docs/adr/0001-architecture.md)
- [Авторизация](docs/auth.md)
- [CLI](docs/cli.md)
- [Ejudge protocol](docs/protocol/ejudge.md)
- [Algocourses protocol](docs/protocol/algocourses.md)
- [Omarchy UI v2](docs/ui/omarchy-integration.md)
- [Legacy audit](docs/legacy-audit.md)

## Безопасность

- Секреты — keyring/env, не в БД и не в git.
- `--insecure-store` — только осознанный fallback (0600).
- Капча algocourses не обходится; только свой аккаунт.
- `tgen submit` без `--yes` ничего не отправляет.

## Удаление

```bash
./uninstall.sh
./uninstall.sh --purge-data   # удалить ~/.config/tgen и ~/.local/share/tgen
```

## Лицензия

MIT.
