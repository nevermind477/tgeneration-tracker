# Авторизация

v2 поддерживает четыре способа, в порядке приоритета:

1. `TGEN_EJUDGE_API_KEY` (env)
2. `TGEN_EJUDGE_LOGIN` + `TGEN_EJUDGE_PASSWORD` (env, логин на каждый контест)
3. API key / SID в OS keyring
4. SID в файле `~/.local/share/tgen/session.json` (только `--insecure-store`)

Публичный рейтинг и дедлайны работают **без** авторизации.

## Переменные окружения

```bash
export TGEN_EJUDGE_LOGIN='123456'
export TGEN_EJUDGE_PASSWORD='...'
export TGEN_EJUDGE_CONTEST='25010'
# или
export TGEN_EJUDGE_API_KEY='AQAA...'
```

Не коммить `.env`. Пароль в argv не передавать — только env или prompt.

## API key

```bash
tgen auth api-key --contest 25010   # ключ для конкретного контеста
tgen auth api-key --delete
tgen auth status
```

Создать ключ автоматически (нужна SID-сессия, не API key):

```bash
tgen auth login --contest 25010
tgen auth create-api-key --contest 25010 --duration 30d
# token сохраняется в keyring; secret показывается ejudge один раз
```

API key привязан к контесту. Для `sync` по всем контестам удобнее
`LOGIN`/`PASSWORD` (v2 логинится на каждый контест) или ключи для каждого
контеста.

## Login/password

```bash
tgen auth login --contest 25010
# SID сохраняется в keyring (per-contest + generic)
```

Если keyring недоступен (headless, нет Secret Service):

```bash
tgen auth login --contest 25010 --insecure-store
# предупреждение: файл 0600, не для shared-машины
```

## Профили

Профиль задаётся в `~/.config/tgen/config.toml`:

```toml
[account]
profile = "default"
```

Ключи keyring: service `tgeneration-tracker`, user
`v1/<profile>/ejudge.algocourses.ru/ejudge_api_key`,
`.../ejudge_session`, `.../ejudge_session:<contest_id>`.

## Logout

```bash
tgen auth logout
```

Удаляет файловую сессию и keyring-записи API key/SID.

## Вход из интерфейса

- Tauri GUI: вкладка «Аккаунт» → логин/пароль или API key.
- Omarchy: вкладка «Аккаунт» в expanded-окне → «Войти».
- После входа daemon синхронизирует посылки сам; стрик и календарь
  используют реальное `run_time` из ejudge.
- Секреты остаются в OS keyring, не в config.toml и не в SQLite.

## Синхронизация посылок

```bash
tgen sync --contest 25010     # один контест
tgen sync                     # все контесты из public standings
tgen activity --days 30
tgen streak
```

`sync` сохраняет посылки в SQLite, считает `solved_tasks` и локальные даты
(с учётом таймзоны). Heatmap/streak строятся по ejudge `run_time`; без auth
daemon и `tgen status` сами фиксируют новые решённые задачи из публичной
таблицы с датой первого наблюдения. Baseline-задачи, решённые до установки,
учитываются в общем числе, но не создают выдуманных дней активности.

## Безопасность

- Секреты не пишутся в БД, логи и git.
- `SID`/`EJSID`/`API key` редактируются в `Debug`/логах.
- Капча algocourses не обходится.
- Только свой аккаунт.
