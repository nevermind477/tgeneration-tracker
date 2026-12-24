# Omarchy UI v2

Новый виджет — `src/qml/`. Он не использует Python и HTTP.
Данные приходят от `tgen-daemon` по NDJSON через
`$XDG_RUNTIME_DIR/tgen/daemon.sock`.

## Файлы

- `TrackerService.qml` — Socket, reconnect, state.
- `BarWidget.qml` — иконка, tooltip, status dot, клики.
- `Panel.qml` — компактный поповер.
- `Dashboard.qml` — expanded-окно с вкладками.
- `Kpi.qml`, `ActionButton.qml` — маленькие компоненты.

## Запуск

```bash
cargo build -p tgen-cli -p tgen-daemon
tgen daemon ensure
```

QML делает best-effort `tgen daemon ensure` при старте, если `tgen` в PATH.

## Состояние

Daemon отдаёт:

```json
{
  "type": "state",
  "v": 1,
  "account": {"profile":"default","course":"c2026","filter":"c2026",
              "student":"...","authenticated":true,"auth_method":"..."},
  "personal": {"name":"...","place":"167-169","score":52,
               "rank_min":167,"rank_max":169,"total_participants":344},
  "streak": {"current":3,"max":10,"active_days":42,"total_solved":68},
  "activity": [{"date":"2026-12-08","solved":2,"attempts":5,"score":200}],
  "heatmaps": {"3m": {"weeks": []}, "6m": {"weeks": []},
               "1y": {"weeks": []}, "all": {"weeks": []}},
  "ui": {"heatmap_period":"6m","recent_runs":1},
  "deadlines": [{"contest_id":25010,"title":"Графы 1",
                 "due_at":"2026-12-19T13:00:00+00:00","due_raw":"..."}],
  "recent_runs": [{"run_id":1,"contest_id":25010,"prob_id":1,
                   "submitted_at":"...","verdict":"Accepted","score":100}],
  "run_count": 42
}
```

## Стиль

- `qs.Commons` / `qs.Ui`: `Commons.Color.*`, `Style.space()`,
  `Style.cornerRadius`, `Style.font.*`.
- Heatmap/activity — оттенки `accent`, не GitHub-зелёный.
- Без хардкод-цветов.
- Без `Column` внутри `Row` с зависимыми `width` (polish loop).

## Настройки в GUI

Вкладка «Аккаунт» выполняет вход в ejudge через daemon (`auth_login`,
`auth_api_key`, `auth_logout`, `sync`). Секреты хранятся в OS keyring.
После входа daemon периодически синхронизирует посылки и стрик использует
реальное время отправки кода, а не дату первого наблюдения из таблицы.

Вкладка «Активность» поддерживает клик по дню: показывает задачи с
контестом и статусом `в туре / дорешка`, плюс режим «только в туре».
Поповер имеет фиксированную высоту; expanded — фиксированный размер,
кнопка «На весь экран» переключает полноэкранный режим.

Вкладка «Настройки» меняет ученика, параллель/фильтр, `heatmap_period`
(3м/6м/1г/всё), `recent_runs` (1/3/5) и уведомления. Изменения уходят
daemon-командой `settings` и сохраняются в `~/.config/tgen/config.toml`.
Daemon раз в минуту проверяет дедлайны и при `notifications.enabled`
отправляет `notify-send` за 24ч/3ч/30м, с дедупликацией через SQLite.

## Ограничения текущего среза

- `Tasks`/`Leaderboard` пока не выведены в expanded — данные есть в CLI,
  но daemon state их пока не отдаёт.
- `Settings` только показывает профиль/подсказки; редактирование — через
  `~/.config/tgen/config.toml`.
- Bootstrap бинаря (`scripts/bootstrap.sh`) ещё не реализован: нужен
  `tgen`/`tgen-daemon` в PATH.
