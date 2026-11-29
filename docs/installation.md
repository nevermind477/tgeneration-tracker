# Установка, обновление и удаление

## Требования

- Omarchy 4.x с Quickshell (Qt 6 / QML)
- `python3` (используется только стандартная библиотека: `urllib`, `json`, `sqlite3`, `fcntl`)
- `jq`, `git` (стандартные зависимости `omarchy plugin`)
- Никаких x86_64-only бинарных зависимостей — полная совместимость с `aarch64` / ARM64.

## Установка через GitHub

```bash
omarchy plugin add https://github.com/nevermind477/omarchy-tgeneration-tracker.git --enable
```

Или вручную в два шага:

```bash
omarchy plugin add https://github.com/nevermind477/omarchy-tgeneration-tracker.git
omarchy plugin enable community.tgeneration-tracker --section right
```

## Установка из локальной папки

```bash
./install.sh --section right --yes
```

Скрипт проверяет манифест через `omarchy plugin validate`, копирует плагин в `~/.config/omarchy/plugins/community.tgeneration-tracker`, пересканирует плагины (`omarchy-shell shell rescanPlugins`) и включает виджет в указанной секции панели.

## Проверка статуса

```bash
omarchy plugin list --json | jq '.[] | select(.id=="community.tgeneration-tracker")'
```

## Обновление

```bash
omarchy plugin update community.tgeneration-tracker
```

## Удаление

Через Omarchy CLI:

```bash
omarchy plugin disable community.tgeneration-tracker
omarchy plugin remove community.tgeneration-tracker --yes
```

Или скриптом:

```bash
./uninstall.sh
# или вместе с локальной базой SQLite и настройками:
./uninstall.sh --purge-data
```
