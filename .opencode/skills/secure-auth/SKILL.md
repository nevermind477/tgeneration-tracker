---
name: Secure Auth
description: Безопасная авторизация T-Generation Tracker v2 — ejudge API key/SID, cookies, keyring, redaction, капча, профили, threat model.
---

# Secure Auth

## 1. Модель угроз

Защищаем:
- пароль ejudge/algocourses;
- SID/EJSID;
- API key `AQAA...`;
- cookies;
- исходники решений и тесты.

Угрозы:
- логи/трейсбэки с секретами;
- случайный коммит `.env`/cookie;
- кража из plaintext-конфига;
- подмена бинаря при bootstrap;
- фишинг/поддельный домен;
- shared-машина/SSH.

## 2. Хранение

Приоритет:
1. OS keyring (`keyring`): Secret Service, Keychain, Credential Manager.
2. env/`--api-key` для CI (не сохранять).
3. fallback-файл `0600` только с явным `--insecure-store` и предупреждением.

Правила:
- пароль не хранить, если можно получить API key/SID;
- SID обновлять по `expire`;
- API key — один раз показать и сохранить;
- `tgen auth logout` удаляет ключи/куки/профиль;
- `tgen auth status` не печатает секреты, только fingerprint.

## 3. Redaction

- `secrecy::SecretString` + `zeroize`.
- Кастомный `Debug` без значений.
- Redact: `SID=`, `EJSID=`, `Authorization:`, `Cookie:`, `password`,
  `api_key`, `token`, `captcha`.
- Логи URL — без query.
- HTTP-клиент — без `debug` тела.
- Panic/backtrace — не печатать env.

## 4. Ejudge

- `login-json` → SID/EJSID; хранить в keyring.
- API key — Bearer; привязан к contest_id.
- Проверять `expire`; за 10% до истечения — refresh.
- При 403/redirect на login — предложить `tgen auth login`.
- Не отправлять пароль повторно чаще, чем нужно.
- Не логировать ответ login.

## 5. Algocourses

- WebView-логин (Tauri) или импорт cookies.
- Капчу не обходить.
- Cookies — `cookie_store`, шифровать/keyring, не в git.
- Logout — `/api/auth/logout` + очистка.

## 6. Профили

```toml
[profiles.default]
course = "c2026"

[profiles.alt]
course = "bs2026"
```

- `--profile` выбирает профиль.
- Секреты — `keyring:tgen/<profile>/ejudge`.
- Переключение не смешивает кэш/БД.
- `tgen auth list` — только имена/fingerprint.

## 7. Bootstrap

- Скачивать только с GitHub Releases репозитория.
- Проверять sha256 (pinned).
- HTTPS + rustls.
- Не запускать `curl | sh` внутри плагина без проверки.
- Лог — без секретов.
- Отказ при несовпадении hash; показать ошибку.

## 8. CLI-гигиена

- `rpassword` для ввода.
- Не принимать пароль аргументом (попадает в history); только prompt/env.
- `--api-key` — предупреждать о history.
- `tgen doctor` — проверка прав файлов, keyring, версии.
- `tgen support` — bundle логов с redaction.

## 9. Тесты

- Секреты не появляются в `Debug`, логах, JSON-выводе.
- `auth logout` удаляет всё.
- expired SID → понятная ошибка.
- 403 → предложение логина.
- fallback-файл имеет `0600`.
- bootstrap отвергает bad sha256.

## 10. Чеклист

- [ ] нет секретов в git/логах/БД
- [ ] keyring используется по умолчанию
- [ ] redaction покрыта тестами
- [ ] `logout` очищает
- [ ] капча не обходится
- [ ] только свой аккаунт
