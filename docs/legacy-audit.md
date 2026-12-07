# Legacy audit — почему v1 работает только как поповер

Дата: 2026-12-08
Версия: `v1` (`main`, commit `d998414`)
Цель: зафиксировать факты перед переписыванием на Rust.

## 1. Что проверено

### Backend работает вручную

```bash
python3 -B src/backend/main.py state
```

Результат: exit code `0`, валидный JSON, размер **~2.3 МБ**.
Поля верхнего уровня: `ok`, `personal`, `streak`, `heatmap`, `tasks`,
`leaderboard`, `dynamics`, `settings`, `meta`.

Вывод: Python-бэкенд не «мёртвый». Проблема в интеграции/UI/объёме данных.

### QML warning в логе

```text
WARN scene: QML Column at .../src/qml/Dashboard.qml[223:13]:
possible QQuickItem::polish() loop
WARN scene: QML Column at .../src/qml/Dashboard.qml[223:13]:
Column called polish() inside updatePolish() of Column
```

Это повторяется в `journalctl --user -u omarchy-shell`.
`Dashboard.qml` — expanded-окно. Поповер (`TrackerPanel.qml`) не содержит
этого блока, поэтому он и остаётся единственным рабочим экраном.

### Причина warning

В `Dashboard.qml` есть `Column` внутри `Row`, у которого:

- `anchors.centerIn: parent`;
- `width: parent.width - Style.space(14)`;
- дочерние `Text` тоже завязаны на `parent.width`.

Такая связка «ширина родителя ← ширина ребёнка ← ширина родителя» вызывает
повторный `polish()` и может подвешивать layout expanded-окна.

### Архитектурные проблемы v1

1. **Python-процесс на каждое действие.** `TrackerService.qml` запускает
   `python3 -B src/backend/main.py <cmd>` для `state`, `search`, `confirm`,
   `settings`, `clear-cache`. Нет демона, нет общего кэша в памяти.
2. **Огромный payload.** Даже компактный поповер получает весь expanded-state
   (~2.3 МБ). JSON парсится в QML JavaScript.
3. **Нет инкрементального state.** Любое изменение = новый полный снимок.
4. **Публичный API не содержит времени посылок.** Heatmap/streak в v1
   начинают собираться только с даты установки; baseline-задачи без дат.
   Отсюда пустые графики у новых пользователей.
5. **Нет авторизации.** Нет source, тестов, точного времени посылок,
   невозможна отправка решений.
6. **Нет кроссплатформенности.** Зависимость от `python3`, XDG, Linux-only
   уведомлений.

## 2. Почему это важно для v2

v2 должен:

- убрать Python;
- держать состояние в демоне;
- отдавать QML только компактный state + данные по запросу;
- считать историю по ejudge `run_time`;
- не блокировать UI на 2.3 МБ JSON;
- сохранить Omarchy-стиль и бар-виджет.

## 3. Воспроизведение

```bash
cd ~/.config/omarchy/plugins/community.tgeneration-tracker
python3 -B src/backend/main.py state | jq '.personal'
journalctl --user -u omarchy-shell --since "10 min ago" | grep -i tgeneration
```

## 4. Вывод

Гипотеза: expanded-окно ломается из-за `polish()` loop, а поповер остаётся
рабочим. Параллельно v1 страдает от процесс-на-запрос и отсутствия auth.
Переписывание на Rust с демоном и компактным IPC устраняет обе причины.
