---
name: Algocourses API
description: Публичный API и HTML algocourses.ru для T-Generation Tracker v2 — standings, контесты, задачи, дедлайны, таймзона, кэш, парсинг. Использовать при работе с рейтингом и дедлайнами.
---

# Algocourses API

Базовый URL: `https://algocourses.ru`

## 1. Публичные endpoint'ы

### Standings

```http
GET /api/standings/{course_id}/{filter_tag}
Accept: application/json
```

Пример: `/api/standings/c2026/c2026`

Структура:

```json
{
  "contests": [
    {
      "contest_id": 25010,
      "task_number": 13,
      "name": "Графы 1",
      "is_acm": false,
      "problems": [
        { "short": "A", "long": "..." }
      ]
    }
  ],
  "filters": ["c2026", "..."],
  "selected_filter": "c2026",
  "standings": [
    {
      "name": "Имя Фамилия",
      "place": "167-169",
      "score": 52,
      "per_contests": [
        { "tasks": [1,1,0], "upsolving": [1,1,0], "score": 7 }
      ]
    }
  ]
}
```

Правила:
- `place` — строка, может быть диапазоном (`167-169`).
- `tasks`/`upsolving` — числовые значения (0/1/2/3/5...), не только bool.
- `contests[].contest_id` совпадает с ejudge `contest_id` (проверено на 25010).
- `standings` может быть большим (сотни участников); не отправлять всё в QML.

### Course HTML

```http
GET /courses/{course_id}
```

Содержит блоки занятий:
- `lesson_date` — дата занятия;
- `lesson_topic` — тема;
- `/courses/{course_id}/standings/{contest_id}` — результаты;
- `/files/{course_id}/{contest_id}.pdf` — условия;
- `Дедлайн: DD.MM.YYYY HH:MM`.

Парсер:
- искать блоки `.course-badge` / `.lesson_date`;
- для каждого contest_id брать ближайший `Дедлайн`;
- не полагаться на порядок, использовать contest_id как ключ.

### PDF

`GET /files/{course_id}/{contest_id}.pdf` — можно скачать локально,
но не обязательно для MVP.

## 2. Auth

```http
POST /api/auth/login
Content-Type: application/json

{ "login": "...", "password": "...", "captcha": "..." }
```

- Yandex SmartCaptcha, invisible, sitekey в `/scripts/auth.js`.
- Без браузера/валидного captcha token логин не пройдёт.
- Сессия — cookies; хранить в keyring/cookie store, не в git.
- Регистрация: `/api/account/register`; сброс: `/api/account/reset`.
- Logout: `/api/auth/logout`.

Для CLI: импорт cookies из Firefox/Chrome (`rookie`) или ручная вставка.
Для GUI: WebView-логин в Tauri, затем сохранить cookies.
**Капчу не обходить.**

## 3. Дедлайны и таймзона

- Формат: `19.12.2026 16:00`.
- Сайт, вероятно, отдаёт московское время; проверить на нескольких дедлайнах.
- В конфиге: `timezone = "Europe/Moscow"` (site) и `display_timezone = local`.
- Хранить в БД как UTC timestamp + исходную строку.
- Показывать локально; в ICS — с TZID.

## 4. Кэш

- `ETag`/`If-Modified-Since`, если сервер отдаёт.
- TTL standings: 5–15 минут; course HTML: 1–6 часов.
- Offline fallback: последний успешный payload + пометка `stale`.
- Не делать параллельно больше 2–4 запросов.
- User-Agent: `tgen/<version> (+https://github.com/nevermind477/tgeneration-tracker)`.

## 5. Модели Rust

```text
algocourses/
├── client.rs
├── standings.rs   # serde-модели
├── course.rs      # HTML-парсер
├── deadlines.rs
├── auth.rs        # cookies/WebView
└── error.rs
```

Требования:
- терпимость к лишним/отсутствующим полям (`#[serde(default)]`);
- `place` — enum/struct для диапазона;
- не падать на пустых `tasks`/`upsolving`;
- все парсеры покрыты фикстурами.

## 6. Ошибки

- 403/429 — backoff, уважать `Retry-After`;
- 5xx — retry с jitter;
- HTML вместо JSON — endpoint изменился, логировать URL без query;
- пустой standings — не ошибка, показать пустое состояние.

## 7. Чеклист

- [ ] фикстуры standings/course
- [ ] тест на `place: "167-169"`
- [ ] тест на отсутствующие optional-поля
- [ ] дедлайн парсится в UTC + local
- [ ] offline fallback
- [ ] нет секретов в логах
