# Algocourses protocol

Базовый URL: `https://algocourses.ru`
Полная версия — `.opencode/skills/algocourses-api/SKILL.md`.

## Public standings

```http
GET /api/standings/{course_id}/{filter_tag}
Accept: application/json
```

Ответ:

```json
{
  "contests": [
    {
      "contest_id": 25010,
      "task_number": 13,
      "name": "Графы 1",
      "is_acm": false,
      "problems": [{"short": "A", "long": "..."}]
    }
  ],
  "filters": ["c2026"],
  "selected_filter": "c2026",
  "standings": [
    {
      "name": "Имя Фамилия",
      "place": "167-169",
      "score": 52,
      "per_contests": [
        {"tasks": [1,1,0], "upsolving": [1,1,0], "score": 7}
      ]
    }
  ]
}
```

Особенности:

- `place` — строка, может быть диапазоном.
- `tasks`/`upsolving` — числа, не bool.
- `contest_id` совпадает с ejudge contest id (проверено 25010).
- `standings` большой; не отправлять целиком в QML.

## Course page

```http
GET /courses/{course_id}
```

Блоки `.course-badge`:

- `.lesson_date` — дата занятия;
- `.lesson_topic` — тема;
- `a[href*="/standings/"]` — contest_id;
- `.contest_name` с `Дедлайн: DD.MM.YYYY HH:MM`;
- `/files/{course_id}/{contest_id}.pdf` — условия.

## Дедлайны

- Формат: `19.12.2026 16:00`.
- Сайт, вероятно, Europe/Moscow; проверить.
- Хранить UTC + исходную строку.
- Показывать локально; ICS — с TZID.

## Auth

```http
POST /api/auth/login
Content-Type: application/json

{"login": "...", "password": "...", "captcha": "..."}
```

- Yandex SmartCaptcha, invisible.
- Headless-обход запрещён.
- CLI: импорт cookies (Firefox/Chrome) или ручная вставка.
- GUI: WebView-логин в Tauri (Phase 5).
- Logout: `/api/auth/logout`.

## Кэш

- standings: 5–15 минут;
- course HTML: 1–6 часов;
- offline fallback + `stale`;
- 2–4 конкурентных запроса;
- ETag/If-Modified-Since, если есть;
- User-Agent `tgen/<version> (+repo)`.

## TODO Phase 0

- [ ] Зафиксировать таймзону дедлайнов.
- [ ] Проверить cookie import для algocourses.
- [ ] Записать sanitized фикстуры standings/course.
- [ ] Проверить поведение при 429/5xx.
