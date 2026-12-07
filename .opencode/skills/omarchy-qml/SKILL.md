---
name: Omarchy QML
description: Интеграция T-Generation Tracker v2 с Omarchy 4 / Quickshell 0.3 — bar widget, popup, expanded, тема, Socket к daemon, bootstrap, анти-паттерны. Использовать перед любой правкой src/qml.
---

# Omarchy QML

Проект: T-Generation Tracker v2. UI — тонкий клиент к `tgen-daemon`.
Никакой сети, Python и бизнес-логики в QML.

## 1. Версии и окружение

- Omarchy 4.x, Quickshell 0.3.x (проверено: 0.3.2).
- Импорты: `QtQuick`, `Quickshell`, `Quickshell.Io`, `qs.Commons`, `qs.Ui`.
- Тема: `~/.config/omarchy/themes/<theme>/colors.toml`.
- Токены: `Commons.Color.*`, `Style.*`.

Проверка:

```bash
qs --version
omarchy plugin validate .
journalctl --user -u omarchy-shell --since "10 min ago"
```

## 2. Обязательные токены

Использовать только их:

```qml
color: Commons.Color.foreground
color: Commons.Color.background
color: Commons.Color.accent
color: Commons.Color.muted
color: Commons.Color.urgent
color: Commons.Color.red
color: Commons.Color.yellow
color: Commons.Color.green

spacing: Style.space(8)
radius: Style.cornerRadius
font.family: Style.font.family
font.pixelSize: Style.font.body
duration: Style.duration
```

Запрещено:
- `#89b4fa`, `#1e1e2e` и любые хардкод-цвета;
- свои шрифты;
- «GitHub green» для heatmap (использовать оттенки `accent`).

## 3. Структура файлов

```text
src/qml/
├── BarWidget.qml          # entry point, IpcHandler
├── TrackerService.qml     # Socket + state + commands
├── TrackerPanel.qml       # compact popup
├── Dashboard.qml          # expanded tabs
├── Settings.qml
├── ActivityHeatmap.qml
├── Leaderboard.qml
├── Tasks.qml
├── Submissions.qml
└── components/
    ├── StatCard.qml
    ├── HeatmapGrid.qml
    └── LineChart.qml
```

## 4. Подключение к daemon

QML не делает HTTP. Он открывает Unix socket / named pipe и читает NDJSON.

```qml
Socket {
    id: socket
    path: Runtime.socketPath
    connected: true
    parser: SplitParser {
        onRead: data => service.receive(data)
    }
    onConnectedChanged: {
        if (connected) service.send({ type: "hello", v: 1 })
        else service.reconnect()
    }
}
```

Правила:
- один `Socket` на приложение;
- `hello` → `state`;
- команды: `refresh`, `query`, `submit`, `settings`, `shutdown`;
- ответы: `result`, `error`, `event`;
- проверять `v` протокола; при несовпадении — показать ошибку, не падать;
- reconnect с backoff (1s → 2s → 5s), не спамить;
- не отправлять тяжёлые запросы при каждом изменении UI.

## 5. Bootstrap бинаря

Плагин не должен требовать Rust у пользователя.

`scripts/bootstrap.sh`:
1. определить `uname -m` (`x86_64`/`aarch64`);
2. проверить `~/.local/share/tgen/bin/tgen --version`;
3. если версия не совпадает с pinned — скачать release asset;
4. проверить sha256;
5. `chmod +x`, атомарно переместить;
6. лог в `$XDG_RUNTIME_DIR/tgen/bootstrap.log`.

QML при старте:
- если бинарь есть — `Process` запускает `tgen daemon ensure`;
- если нет — показать кнопку «Установить backend» / запустить bootstrap;
- не скачивать бинарь на каждом открытии поповера.

## 6. BarWidget

- Наследовать `BarWidget`, `moduleName: "community.tgeneration-tracker"`.
- `IpcHandler` с `open/close/toggle/refresh/expand`.
- Иконка — shield/T через `Canvas`, как сейчас.
- Tooltip: место, score, streak, ближайший дедлайн, offline.
- Status dot: loading / setup / offline / ok.
- Клики: left toggle, middle refresh, right expanded.
- Не блокировать бар синхронными вызовами.

## 7. Popup и Expanded

- Popup — компактно: место, score, streak, 3 ближайших дедлайна, последние 3 посылки.
- Expanded — вкладки: Overview, Tasks, Submissions, Deadlines, Leaderboard, Settings.
- Данные грузить по вкладке (`query`), не всё сразу.
- Списки — `ListView` с `model`, не сотни `Repeater`.
- Не создавать `Column` внутри `Row` с `width: parent.width - sibling.width`
  и `anchors.centerIn` — это вызывает `polish()` loop.
- Для длинных таблиц — `ListView` + `clip: true` + `ScrollBar`.
- Пустые состояния и ошибки — явные, с действием («Повторить», «Войти»).

## 8. Стиль

- Фон: `Commons.Color.background`, панели — `lighter_background`/`dark_background`.
- Границы: `Commons.Color.muted` с низкой opacity.
- Акцент: `accent`; опасность: `urgent`/`red`; успех: `green`.
- Радиусы: `Style.cornerRadius`; отступы: `Style.space(4/8/12/16)`.
- Шрифт: `Style.font.family`, размеры `caption/body/bodySmall/title`.
- Анимации 120–180 мс, без «прыжков» layout.
- Heatmap: 5 уровней `accent` с opacity 0.15/0.3/0.55/0.8/1.0.
- Иконки — SVG или Canvas; не тащить иконочные шрифты.

## 9. Анти-паттерны

| Плохо | Почему | Как |
|---|---|---|
| `python3` в QML | PATH, 2.3 МБ JSON, лаги | daemon + NDJSON |
| сеть в QML | блокировки, секреты | только daemon |
| `Column` в `Row` с зависимыми width | polish loop | `RowLayout`/`ColumnLayout` |
| сотни `Repeater` | медленный layout | `ListView` |
| хардкод цветов | ломает темы | `Commons.Color`/`Style` |
| загрузка всех данных при старте | лаги | lazy по вкладкам |
| `Process` на каждое действие | overhead | persistent daemon |
| игнор `journalctl` | warnings копятся | проверять после изменений |

## 10. Проверка

```bash
omarchy plugin validate .
omarchy-shell shell rescanPlugins
journalctl --user -u omarchy-shell --since "5 min ago" | grep -i tgeneration
```

Чеклист:
- [ ] нет Python/HTTP в QML
- [ ] нет `polish()` loop в логе
- [ ] тема меняется без перезапуска
- [ ] bar/popup/expanded работают на x86_64 и aarch64
- [ ] нет хардкод-цветов
- [ ] ошибки daemon видны пользователю
- [ ] память < 100 МБ, старт < 200 мс
