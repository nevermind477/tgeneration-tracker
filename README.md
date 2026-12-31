# T-Generation Tracker

> [!IMPORTANT]
> **Проект закрыт и больше не поддерживается.**
> Почти весь функционал перенесён на сайт T-Generation (algocourses.ru), поэтому отдельная утилита больше не нужна. Репозиторий переведён в архив; установка, обновление и поддержка прекращены.
>
> **Project closed / archived.** Most functionality now lives on the T-Generation website, so this standalone tracker is no longer needed.


Плагин для **Omarchy 4 / Quickshell (Qt 6 / QML)** (`aarch64` и `x86_64`), добавляющий в верхнюю панель трекер результатов, рейтинга, задач, Win Streak и GitHub-style Activity Heatmap по открытым данным [algocourses.ru](https://algocourses.ru).

**ID плагина:** `community.tgeneration-tracker`

## Возможности

- Иконка `T` в верхней панели с tooltip (место, баллы, винстрик) и индикатором состояния.
- Компактная всплывающая панель и расширенное окно аналитики в цветах текущей темы Omarchy.
- Поиск и подтверждение ученика по ФИО и параллели (`c2026`, `bs2026`, `b2026`, `xs2026`, `x2026`, `munic2026`) без логина и пароля.
- Личный рейтинг с учётом ничьих, полная таблица участников, аналитика задач с процентом решивших и шкалой сложности.
- Win Streak, GitHub-style Activity Heatmap (`3m` / `6m` / `1y` / `all`), локальный SQLite-кэш и автообновление.

## Зависимости

- **Omarchy 4.x** (Quickshell, Qt 6 / QML)
- `python3` (только стандартная библиотека, без сторонних пакетов)
- `git`, `jq` (стандартные зависимости `omarchy plugin`)
- `libnotify` (`notify-send`, опционально — для уведомлений)

No `sudo` or `pkexec` is required.

## Установка

Через Omarchy Plugin Manager:

```bash
omarchy plugin add https://github.com/nevermind477/tgeneration-tracker.git --enable
```

Локально из клонированного репозитория:

```bash
./install.sh --section right --yes
```

## Обновление и удаление

Обновление:

```bash
omarchy plugin update community.tgeneration-tracker
```

Выключение и удаление:

```bash
omarchy plugin disable community.tgeneration-tracker
omarchy plugin remove community.tgeneration-tracker --yes
```

Либо через скрипт удаления (опционально с флагом `--purge-data` для очистки SQLite-базы и настроек):

```bash
./uninstall.sh
```

## Лицензия

Распространяется под лицензией [MIT](LICENSE).
