---
name: Ejudge Protocol
description: Точный протокол ejudge.algocourses.ru для T-Generation Tracker v2 — login, SID, API key, список посылок, source, тесты, submit, ошибки. Использовать перед любой работой с ejudge.
---

# Ejudge Protocol

Базовый URL: `https://ejudge.algocourses.ru`
CGI: `/cgi-bin/new-client`

> Все примеры — sanitized. Реальные логины, пароли, SID, cookies, API keys
> и исходники решений **никогда** не коммитить и не логировать.

## 1. Контекст

Ejudge — авторитетный источник:
- списка посылок пользователя;
- вердиктов, score, пройденных тестов;
- исходников (если разрешено контестом);
- деталей тестов и compiler output;
- отправки решений.

Публичная таблица algocourses **не содержит** времени и деталей посылок.

## 2. Идентификаторы

- `contest_id` — ejudge contest id. Для T-Generation совпадает с id контеста
  из algocourses standings (проверено на `25010`).
- `prob_id` — внутренний id задачи в контесте (не буква `A`).
- `lang_id` — внутренний id языка; можно передавать short name, если ejudge
  это поддерживает, но надёжнее получить список из формы submit.
- `run_id` — id посылки.
- `SID` — id сессии (hex, 16 символов).
- `EJSID` — client key (hex, 16 символов).

## 3. Login: HTML-форма

`GET /cgi-bin/new-client?contest_id={contest_id}`

Форма:

```text
POST /cgi-bin/new-client
Content-Type: application/x-www-form-urlencoded

contest_id={contest_id}
role=0
prob_name=
login={login}
password={password}
locale_id=1
action_2=Войти
```

Ответ: redirect/HTML с `SID` и cookies. Парсить `SID` из URL/HTML,
cookie `EJSID` — из `Set-Cookie`.

## 4. Login: JSON

`POST /cgi-bin/new-client?contest_id={contest_id}&action=login-json`
`Content-Type: application/x-www-form-urlencoded`

```text
login={login}
password={password}
```

Успех:

```json
{
  "ok": true,
  "result": {
    "user_id": 123456,
    "user_login": "123456",
    "user_name": "Имя Фамилия",
    "session": "0123456789abcdef-0123456789abcdef",
    "SID": "0123456789abcdef",
    "EJSID": "0123456789abcdef",
    "contest_id": 25010,
    "expire": 1790000000
  }
}
```

Ошибка:

```json
{
  "ok": false,
  "error": {
    "num": 29,
    "symbol": "ERR_PERMISSION_DENIED",
    "message": "Permission denied",
    "log_id": "deadbeef"
  }
}
```

Правила:
- `SID`/`EJSID` — 16 hex. Для запросов нужны **оба**: `SID` в query/body и
  `Cookie: EJSID=<...>`. Один SID без cookie не работает.
- `expire` — Unix time; обновлять заранее.
- Если `login-json` недоступен — fallback на HTML-форму.

## 5. API key (рекомендуемый способ)

Ejudge поддерживает Bearer-ключи:

```http
Authorization: Bearer AQAA<43 base64url chars>
```

Ключ создаётся в кабинете:
- `POST /cgi-bin/new-client?contest_id=...&action=create-api-key`
  с form `SID=<sid>&key_duration=<seconds>` и `Cookie: EJSID=<ejsid>`.
- `key_duration=0` — бессрочно; лучше 30d/1y.
- Успех — HTML «API key created» с `<tt>token</tt>` и `<tt>secret</tt>`
  (43 base64url). Secret показывается один раз; token остаётся в списке.
- Лимит: 10 ключей на пользователя.
- `api-keys-page`/`create-api-key` недоступны в token mode.

Ограничения:
- ключ привязан к contest_id;
- `create-api-key`/`api-keys-page` недоступны в token mode;
- expiry может быть задан.

Fallback: если создание ключа не удалось, хранить SID+EJSID и обновлять
логином/паролем.

## 6. Список посылок

`GET /cgi-bin/new-client?SID=...&contest_id={id}&action=list-runs-json[&prob_id={prob_id}]`

Ответ:

```json
{
  "ok": true,
  "server_time": 1790000000,
  "result": {
    "runs": [
      {
        "run_id": 1234567,
        "prob_id": 3,
        "run_time": 1790000000,
        "status": 0,
        "failed_test": 5,
        "passed_tests": 4,
        "score": 40
      }
    ]
  }
}
```

Поля `failed_test`, `passed_tests`, `score` могут отсутствовать —
это нормально, UI не должен падать.

`status` — числовой код ejudge; нужна таблица маппинга в человекочитаемый
вердикт (`OK`, `WA`, `TL`, `ML`, `RE`, `CE`, `PE`, `Partial`, ...).
Точный маппинг — в `docs/protocol/ejudge.md` и `fixtures/ejudge/statuses.json`.

## 7. Детали посылки

`GET ...&action=run-status-json&run_id={run_id}&enable_content=1`

Возвращает:
- `run_id`, `status`, `status_str`, `run_time`, `prob_id`, `prob_name`;
- `score`, `tests_passed`, `failed_test`;
- `compiler_output` (если доступен);
- флаги доступности source/report.

Если source нужен отдельно:
`GET ...&action=view-source&run_id={run_id}` — HTML, парсить `<pre>`.
Показывать source только если ejudge его разрешает.

## 8. Тесты

`GET ...&action=run-test-json&run_id={run_id}&num={test_num}&index={index}`
`index` — тип содержимого (input/output/expected/checker comment и т.п.).
Параметры `offset`, `length` — для больших данных.

Если тест скрыт — вернуть понятную ошибку, не пытаться обойти.

## 9. Submit

`POST /cgi-bin/new-client`
`Content-Type: multipart/form-data`

```text
SID={sid}
contest_id={contest_id}
prob_id={prob_id}
lang_id={lang_id}
file=@solution.cpp
# или
text_form={source}
action_40=Отправить!
```

Альтернативно symbolic action `submit-run`.

Правила:
- не отправлять без подтверждения или `--yes`;
- rate-limit: не чаще 1 отправки в 5–10 секунд;
- проверять размер файла и кодировку;
- не логировать source;
- ответ — HTML/redirect; успех определять по `Location`/странице статуса,
  а не только по HTTP 200.

## 10. Ошибки и устойчивость

Обрабатывать:
- 403 / `ERR_PERMISSION_DENIED` — истёк SID, нет прав, скрытый контест;
- redirect на login — сессия умерла;
- HTML вместо JSON — endpoint недоступен/изменился;
- `contest is not managed` / `closed`;
- `invalid prob_id` / `invalid lang_id`;
- `file is not specified`;
- rate limit/5xx — backoff + jitter;
- CAPTCHA отсутствует в ejudge (не путать с algocourses).

Логировать: URL без query-секретов, HTTP status, `error.symbol`, `log_id`.
Не логировать: `SID`, `EJSID`, cookies, `Authorization`, source, тесты.

## 11. Rust-клиент

Рекомендуемая структура:

```text
tgen-core/src/ejudge/
├── client.rs      # reqwest, cookies, retry, auth
├── auth.rs        # login-json, SID, API key
├── runs.rs        # list-runs, run-status, source, tests
├── submit.rs      # multipart
├── models.rs      # serde-модели
├── status.rs      # числовой status -> verdict
└── error.rs       # EjudgeError
```

Требования:
- `reqwest::Client` с `cookie_store` и rustls;
- таймауты 10–20 с;
- 2–4 конкурентных запроса;
- идемпотентные GET можно кэшировать;
- submit — никогда не retry автоматически без проверки, что посылка не создалась.

## 12. Чеклист перед PR

- [ ] нет секретов в коде/фикстурах/логах
- [ ] есть тест на `login-json` success/error
- [ ] есть тест на list-runs с отсутствующими optional-полями
- [ ] есть тест на expired SID
- [ ] submit не срабатывает без `--yes`
- [ ] статусы маппятся и покрыты фикстурой
- [ ] `docs/protocol/ejudge.md` обновлён
