# T-Generation Tracker — Omarchy Plugin

Плагин для **Omarchy 4 / Quickshell (Qt 6 / QML)** на ARM64 (`aarch64`) и x86_64, позволяющий ученикам курса **Т-Поколение** отслеживать результаты, рейтинг, аналитику задач, Win Streak и GitHub-style Activity Heatmap по реальным данным [algocourses.ru](https://algocourses.ru).

**ID плагина:** `community.tgeneration-tracker`

## Возможности

- **Интеграция в верхнюю панель Omarchy:** иконка с адаптацией к теме, tooltip с местом и винстриком, индикатор отсутствия/офлайн-данных, левый клик открывает компактный popup, средний — обновление, правый — расширенную аналитику.
- **Первоначальная настройка без пароля:** ввод ФИО, выбор параллели (`c2026`, `bs2026`, `b2026`, `xs2026`, `x2026`, `munic2026`), фильтр по городу/группе и подтверждение найденного профиля.
- **Личный рейтинг и таблица параллели:** место по правилам AlgoCourses (с учётом ничьих), участники выше/ниже, отставание от соседа сверху и отрыв от соседа снизу, полная таблица с подсветкой пользователя и режимами по контестам / по задачам.
- **Аналитика задач:** процент решивших с честным знаменателем (участники с подтверждёнными данными и вся таблица), визуальная шкала сложности, место по каждой задаче, сортировка по номеру, сложности, % решивших и баллам.
- **Win Streak и GitHub-style Activity Heatmap:** локальный часовой пояс, настраиваемые пороги интенсивности (по умолчанию `0 / 1 / 2-3 / 4-5 / 6+`), периоды `3 мес / 6 мес / 1 год / всё время`, подробности по клику на день, SQLite-дедупликация задач.
- **Динамика прогресса:** графики баллов, места в рейтинге и решённых задач по дням на основе сохранённых снимков в SQLite.

## Быстрая установка через Omarchy Plugin Manager

После публикации репозитория на GitHub:

```bash
omarchy plugin add https://github.com/USERNAME/omarchy-tgeneration-tracker.git --enable
```

Или локально из клонированного репозитория:

```bash
chmod +x install.sh uninstall.sh
./install.sh --yes
```

## Обновление и удаление

- **Обновление:** `omarchy plugin update community.tgeneration-tracker`
- **Выключение:** `omarchy plugin disable community.tgeneration-tracker`
- **Удаление:** `omarchy plugin remove community.tgeneration-tracker` (или `./uninstall.sh`, с `--purge-data` для удаления локальной базы SQLite и настроек).

Подробнее: [docs/installation.md](docs/installation.md) и [docs/architecture.md](docs/architecture.md).
