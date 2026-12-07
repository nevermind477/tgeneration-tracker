# Ejudge protocol

Базовый URL: `https://ejudge.algocourses.ru`
CGI: `/cgi-bin/new-client`

Полная версия с примерами и чеклистом — в
`.opencode/skills/ejudge-protocol/SKILL.md`.

> Статус: endpoint'ы подтверждены исходниками ejudge и страницей логина.
> End-to-end проверка с реальным аккаунтом — Phase 0, отметить здесь результат.

## Идентификаторы

| Поле | Значение |
|---|---|
| `contest_id` | id контеста; совпадает с algocourses standings (проверено на 25010) |
| `prob_id` | внутренний id задачи |
| `lang_id` | внутренний id языка |
| `run_id` | id посылки |
| `SID` | id сессии (hex 16) |
| `EJSID` | client key (hex 16) |

## Login

### HTML

```http
POST /cgi-bin/new-client
Content-Type: application/x-www-form-urlencoded

contest_id=25010&role=0&prob_name=&login=USER&password=PASS&locale_id=1&action_2=Войти
```

### JSON

```http
POST /cgi-bin/new-client?contest_id=25010&action=login-json
Content-Type: application/x-www-form-urlencoded

login=USER&password=PASS
```

Успех:

```json
{
  "ok": true,
  "result": {
    "user_id": 1,
    "user_login": "USER",
    "user_name": "Имя Фамилия",
    "SID": "<redacted>",
    "EJSID": "<redacted>",
    "contest_id": 25010,
    "expire": 1790000000
  }
}
```

Ошибка:

```json
{"ok":false,"error":{"num":29,"symbol":"ERR_PERMISSION_DENIED","message":"Permission denied"}}
```

## API key

```http
Authorization: Bearer AQAA<43 base64url chars>
```

- Создаётся из SID-сессии:
  `POST ...&action=create-api-key` form `SID`, `key_duration` +
  `Cookie: EJSID=<ejsid>`.
- `key_duration=0` — бессрочно; 30d/1y предпочтительнее.
- Успех — HTML «API key created», `<tt>token</tt>` + `<tt>secret</tt>`
  (43 base64url). Secret показывается один раз; token остаётся в списке.
- Лимит 10 ключей на пользователя.
- `api-keys-page`/`create-api-key` недоступны в token mode.
- `SID` без `EJSID` cookie не работает.

## Runs

```http
GET /cgi-bin/new-client?contest_id=25010&SID=<redacted>&action=list-runs-json
GET /cgi-bin/new-client?contest_id=25010&SID=<redacted>&action=list-runs-json&prob_id=3
```

```json
{
  "ok": true,
  "result": {
    "runs": [
      {"run_id": 123, "prob_id": 3, "run_time": 1790000000, "status": 0,
       "failed_test": 5, "passed_tests": 4, "score": 40}
    ]
  }
}
```

`failed_test`, `passed_tests`, `score` могут отсутствовать.

## Run details

```http
GET ...&action=run-status-json&run_id=123&enable_content=1
GET ...&action=view-source&run_id=123
```

`run-status-json` — вердикт, score, тесты, compiler output.
`view-source` — HTML, парсить `<pre>`; показывать только если разрешено.

## Tests

```http
GET ...&action=run-test-json&run_id=123&num=5&index=0
```

`index` — тип содержимого (input/output/expected/comment).
`offset`, `length` — для больших данных.

## Submit

```http
POST /cgi-bin/new-client
Content-Type: multipart/form-data

SID=<redacted>
contest_id=25010
prob_id=3
lang_id=1
file=@solution.cpp
action_40=Отправить!
```

Альтернативно `submit-run`. Ответ — HTML/redirect; успех проверять по
`Location`/странице, не только по HTTP 200.

## Статусы

| Код | Метка |
|---|---|
| 0 | OK |
| 1 | CE |
| 2 | RTE |
| 3 | TL |
| 4 | PE |
| 5 | WA |
| 6 | CF |
| 7 | Partial |
| 8 | Accepted |
| 9 | Ignored |
| 10 | DQ |
| 11 | Pending |
| 12 | ML |
| 13 | Security |
| 14 | Style |
| 15 | Wall TL |
| 16 | Pending review |
| 17 | Rejected |
| 18 | Skipped |
| 19 | Sync |
| 23 | Summoned |
| 96 | Running |
| 97 | Compiled |
| 98 | Compiling |
| 99 | Available |

## Ошибки

- 403 / `ERR_PERMISSION_DENIED` — истёк SID/нет прав.
- redirect на login — сессия умерла.
- HTML вместо JSON — endpoint изменился.
- `invalid prob_id` / `invalid lang_id`.
- 5xx/429 — backoff + jitter.

## TODO Phase 0

- [ ] Проверить `login-json` с тестовым аккаунтом.
- [ ] Проверить создание API key и Bearer-запрос.
- [ ] Проверить `list-runs-json` и `run-status-json`.
- [ ] Проверить `view-source` и `run-test-json` (видимость).
- [ ] Проверить submit multipart и определить успех.
- [ ] Записать sanitized фикстуры в `fixtures/ejudge/`.
