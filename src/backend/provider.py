"""Data provider for AlgoCourses (official JSON API + HTML discovery/fallback)."""

from __future__ import annotations

import json
import re
import time
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from typing import Any

BASE_URL = "https://algocourses.ru"
USER_AGENT = "omarchy-tgeneration-tracker/1.0 (+https://algocourses.ru)"

# Known parallels as offline/discovery fallback; live discovery refreshes this list.
DEFAULT_COURSES: list[dict[str, str]] = [
    {"id": "c2026", "name": "Параллель C", "description": "Основы олимпиадного программирования"},
    {"id": "bs2026", "name": "Параллель BS", "description": "Подготовка к муниципальному и региональному этапам ВсОШ"},
    {"id": "b2026", "name": "Параллель B", "description": "Подготовка к региональному этапу ВсОШ"},
    {"id": "xs2026", "name": "Параллель XS", "description": "Продвинутая подготовка к заключительному этапу ВсОШ"},
    {"id": "x2026", "name": "Параллель X", "description": "Заключительный этап ВсОШ по информатике"},
    {"id": "munic2026", "name": "Сборы к муниципальному этапу 2026", "description": "Разбор базовых тем (IOI)"},
]


class ProviderError(Exception):
    """Raised when AlgoCourses data cannot be retrieved or decoded."""


@dataclass(frozen=True)
class FetchResult:
    """Result returned by AlgoCourses fetch operations."""

    payload: dict[str, Any]
    source: str  # "api" | "html"
    fetched_at: float
    course_meta: dict[str, dict[str, str]]


def _http_get(url: str, timeout: float = 15.0) -> str:
    req = urllib.request.Request(
        url,
        headers={
            "User-Agent": USER_AGENT,
            "Accept": "application/json, text/html;q=0.9, */*;q=0.8",
            "Accept-Language": "ru-RU,ru;q=0.9,en;q=0.8",
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            charset = resp.headers.get_content_charset() or "utf-8"
            return resp.read().decode(charset, errors="replace")
    except urllib.error.HTTPError as exc:
        raise ProviderError(f"HTTP {exc.code} при запросе {url}") from exc
    except urllib.error.URLError as exc:
        raise ProviderError(f"Ошибка сети при запросе {url}: {exc.reason}") from exc
    except TimeoutError as exc:
        raise ProviderError(f"Таймаут запроса {url}") from exc


def fetch_courses(timeout: float = 12.0) -> list[dict[str, str]]:
    """Discover available parallels/courses from AlgoCourses pages, with safe fallback."""
    discovered: dict[str, dict[str, str]] = {}

    for page_path in ("/pages/algo2026", "/"):
        try:
            html_text = _http_get(f"{BASE_URL}{page_path}", timeout=timeout)
        except ProviderError:
            continue

        pattern = re.compile(
            r'<a[^>]*href=["\']/courses/([A-Za-z0-9_-]+)["\'][^>]*>(.*?)</a>',
            re.S | re.I,
        )
        for match in pattern.finditer(html_text):
            course_id = match.group(1).strip()
            if not course_id or course_id in discovered:
                continue
            inner = match.group(2)
            title_match = re.search(r"<h[1-4][^>]*>(.*?)</h[1-4]>", inner, re.S | re.I)
            raw_title = title_match.group(1) if title_match else inner
            clean_title = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", raw_title)).strip()
            if not clean_title:
                clean_title = course_id
            desc_text = ""
            if title_match:
                rest = inner[title_match.end() :]
                desc_text = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", rest)).strip()
            # Skip courses without standings (e.g. info-only pages if known)
            discovered[course_id] = {
                "id": course_id,
                "name": clean_title,
                "description": desc_text,
            }

    if not discovered:
        return [dict(item) for item in DEFAULT_COURSES]

    # Preserve canonical parallel order first, then any additional discovered courses.
    ordered_ids = [c["id"] for c in DEFAULT_COURSES]
    result: list[dict[str, str]] = []
    for cid in ordered_ids:
        if cid in discovered:
            result.append(discovered.pop(cid))
        elif cid != "munic2026":
            # Keep default parallels only if discovered or known; munic2026 is appended if found.
            pass
    for item in discovered.values():
        if item["id"] in {"toi2026", "mini-cpp"}:
            continue
        result.append(item)
    return result or [dict(item) for item in DEFAULT_COURSES]


def fetch_course_contest_metadata(course_id: str, timeout: float = 10.0) -> dict[str, dict[str, str]]:
    """Fetch lesson dates and deadlines from /courses/<course_id> HTML if available."""
    safe_course = urllib.parse.quote(course_id.strip(), safe="")
    try:
        html_text = _http_get(f"{BASE_URL}/courses/{safe_course}", timeout=timeout)
    except ProviderError:
        return {}

    meta: dict[str, dict[str, str]] = {}
    # Each lesson block typically contains lesson_date, lesson_topic, standings/<id>, and Дедлайн: ...
    block_pattern = re.compile(
        r'<div[^>]*class=["\'][^"\']*lesson_date[^"\']*["\'][^>]*>(.*?)</div>(.*?)(?=<div[^>]*class=["\'][^"\']*lesson_date|$)',
        re.S | re.I,
    )
    for m in block_pattern.finditer(html_text):
        lesson_date = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", "", m.group(1))).strip()
        body = m.group(2)
        for cid_match in re.finditer(r'/standings/(\d+)', body):
            cid = cid_match.group(1)
            deadline_match = re.search(r"Дедлайн:\s*([0-9.: ]+)", body[cid_match.end() : cid_match.end() + 400])
            meta[cid] = {
                "lesson_date": lesson_date,
                "deadline": deadline_match.group(1).strip() if deadline_match else "",
            }
    return meta


def fetch_standings(
    course_id: str,
    filter_tag: str | None = None,
    timeout: float = 15.0,
    include_course_meta: bool = True,
) -> FetchResult:
    """Fetch standings JSON from AlgoCourses official API (with safe validation)."""
    course = course_id.strip()
    if not course:
        raise ProviderError("Не указана учебная параллель")
    tag = (filter_tag or course).strip()

    safe_course = urllib.parse.quote(course, safe="")
    safe_tag = urllib.parse.quote(tag, safe="~-")
    api_url = f"{BASE_URL}/api/standings/{safe_course}/{safe_tag}"

    raw_text = _http_get(api_url, timeout=timeout)
    try:
        payload = json.loads(raw_text)
    except json.JSONDecodeError as exc:
        raise ProviderError(f"Некорректный JSON от {api_url}: {exc}") from exc

    if not isinstance(payload, dict) or "contests" not in payload or "standings" not in payload:
        raise ProviderError(f"Неожиданная структура ответа API от {api_url}")

    course_meta = fetch_course_contest_metadata(course, timeout=8.0) if include_course_meta else {}
    return FetchResult(
        payload=payload,
        source="api",
        fetched_at=time.time(),
        course_meta=course_meta,
    )
