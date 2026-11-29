"""Update coordinator with request deduplication, caching, offline fallback, and notifications."""

from __future__ import annotations

import fcntl
import shutil
import subprocess
import time
from contextlib import contextmanager
from datetime import datetime
from pathlib import Path
from typing import Any, Iterator

from activity import build_activity_heatmap
from database import TrackerDatabase, get_data_dir, load_config, make_student_key, save_config
from parser import ParsedStandings, parse_standings
from provider import DEFAULT_COURSES, ProviderError, fetch_courses, fetch_standings
from statistics import (
    build_leaderboard,
    build_personal_rating,
    build_progress_dynamics,
    build_task_analytics,
)
from streak import compute_win_streak
from student import find_student_matches, get_student_exact


@contextmanager
def _fetch_lock(lock_name: str) -> Iterator[bool]:
    """Acquire non-blocking lock; if held, block until the active fetch finishes."""
    lock_dir = get_data_dir()
    lock_dir.mkdir(parents=True, exist_ok=True)
    lock_path = lock_dir / f"{lock_name}.lock"
    with open(lock_path, "w", encoding="utf-8") as handle:
        acquired_immediately = True
        try:
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            acquired_immediately = False
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX)
        try:
            yield acquired_immediately
        finally:
            fcntl.flock(handle.fileno(), fcntl.LOCK_UN)


def _send_notification(title: str, body: str) -> None:
    if not shutil.which("notify-send"):
        return
    try:
        subprocess.run(
            ["notify-send", "-a", "T-Generation Tracker", title, body],
            check=False,
            timeout=3,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
    except Exception:
        pass


def get_courses(db: TrackerDatabase, force: bool = False) -> list[dict[str, str]]:
    cached = db.load_courses_cache()
    if cached and not force:
        return cached
    try:
        courses = fetch_courses()
        db.save_courses_cache(courses)
        return courses
    except Exception:
        return cached or [dict(c) for c in DEFAULT_COURSES]


def load_standings_with_cache(
    db: TrackerDatabase,
    course_id: str,
    filter_tag: str,
    force: bool = False,
    max_age_seconds: int = 900,
) -> tuple[ParsedStandings | None, dict[str, Any]]:
    """Load standings from network or cache with lock deduplication."""
    meta: dict[str, Any] = {
        "from_cache": False,
        "offline": False,
        "error": "",
        "updated_at_iso": "",
        "updated_at_hhmm": "--:--",
    }

    with _fetch_lock(f"fetch_{course_id}_{filter_tag}") as was_free:
        cached = db.load_standings_cache(course_id, filter_tag)
        now = time.time()
        # If another process just refreshed while we waited on the lock, reuse it!
        if cached and not was_free and (now - cached["fetched_at"]) < 10.0:
            force = False

        if cached and not force and (now - cached["fetched_at"]) < max_age_seconds:
            parsed = parse_standings(course_id, cached["payload"], cached["course_meta"])
            dt = datetime.fromtimestamp(cached["fetched_at"]).astimezone()
            meta["from_cache"] = True
            meta["updated_at_iso"] = cached["updated_at_iso"]
            meta["updated_at_hhmm"] = dt.strftime("%H:%M")
            return parsed, meta

        try:
            fetched = fetch_standings(course_id, filter_tag)
            db.save_standings_cache(
                course_id,
                filter_tag,
                fetched.fetched_at,
                fetched.payload,
                fetched.course_meta,
            )
            parsed = parse_standings(course_id, fetched.payload, fetched.course_meta)
            dt = datetime.fromtimestamp(fetched.fetched_at).astimezone()
            meta["from_cache"] = False
            meta["updated_at_iso"] = dt.isoformat(timespec="seconds")
            meta["updated_at_hhmm"] = dt.strftime("%H:%M")
            return parsed, meta
        except ProviderError as exc:
            meta["error"] = str(exc)
            if cached:
                parsed = parse_standings(course_id, cached["payload"], cached["course_meta"])
                dt = datetime.fromtimestamp(cached["fetched_at"]).astimezone()
                meta["from_cache"] = True
                meta["offline"] = True
                meta["updated_at_iso"] = cached["updated_at_iso"]
                meta["updated_at_hhmm"] = dt.strftime("%H:%M")
                return parsed, meta
            meta["offline"] = True
            return None, meta


def search_students(
    db: TrackerDatabase,
    course_id: str,
    filter_tag: str,
    query: str,
    force: bool = False,
) -> dict[str, Any]:
    """Fetch standings for a course/filter and return ranked student matches."""
    parsed, fetch_meta = load_standings_with_cache(
        db, course_id, filter_tag or course_id, force=force, max_age_seconds=300
    )
    if parsed is None:
        return {
            "ok": False,
            "error": fetch_meta["error"] or "Не удалось загрузить таблицу параллели",
            "matches": [],
            "filters": [],
            "total_participants": 0,
        }

    candidates = [c.to_dict() for c in find_student_matches(query, parsed.students, limit=25)]
    return {
        "ok": True,
        "error": fetch_meta["error"],
        "offline": fetch_meta["offline"],
        "course_id": parsed.course_id,
        "selected_filter": parsed.selected_filter,
        "filters": parsed.filters,
        "total_participants": len(parsed.students),
        "matches": candidates,
    }


def build_full_state(
    db: TrackerDatabase | None = None,
    config_path: Path | None = None,
    force: bool = False,
    period: str | None = None,
    sort_by: str = "number",
    sort_desc: bool = False,
) -> dict[str, Any]:
    """Build complete JSON state consumed by QML BarWidget, Popup, and ExpandedWindow."""
    database = db or TrackerDatabase()
    cfg = load_config(config_path)
    meta_rows = database.get_meta()
    courses = get_courses(database, force=False)

    active_period = period if period in ("3m", "6m", "1y", "all") else cfg["heatmap_period"]
    course_name = next((c["name"] for c in courses if c["id"] == cfg["course_id"]), cfg["course_id"])

    base_meta = {
        "first_run_at": meta_rows.get("first_run_at", ""),
        "history_start_date": meta_rows.get("history_start_date", ""),
        "course_name": course_name,
        "courses": courses,
    }

    if not cfg["student_name"]:
        return {
            "ok": True,
            "setup_required": True,
            "student_found": False,
            "error": "",
            "offline": False,
            "updated_at_hhmm": "--:--",
            "updated_at_iso": "",
            "settings": cfg,
            "meta": base_meta,
        }

    max_age = int(cfg["refresh_interval_minutes"]) * 60
    parsed, fetch_meta = load_standings_with_cache(
        database,
        cfg["course_id"],
        cfg["filter_tag"],
        force=force,
        max_age_seconds=max_age,
    )

    if parsed is None:
        return {
            "ok": False,
            "setup_required": False,
            "student_found": False,
            "error": fetch_meta["error"] or "Нет подключения к AlgoCourses и отсутствует локальный кэш",
            "offline": True,
            "updated_at_hhmm": fetch_meta["updated_at_hhmm"],
            "updated_at_iso": fetch_meta["updated_at_iso"],
            "settings": cfg,
            "meta": base_meta,
        }

    student = get_student_exact(cfg["student_name"], parsed.students)
    if student is None:
        suggestions = [c.to_dict() for c in find_student_matches(cfg["student_name"], parsed.students, limit=10)]
        return {
            "ok": True,
            "setup_required": False,
            "student_found": False,
            "error": f"Ученик «{cfg['student_name']}» не найден в таблице {course_name}",
            "offline": fetch_meta["offline"],
            "updated_at_hhmm": fetch_meta["updated_at_hhmm"],
            "updated_at_iso": fetch_meta["updated_at_iso"],
            "suggestions": suggestions,
            "filters": parsed.filters,
            "settings": cfg,
            "meta": base_meta,
        }

    student_key = make_student_key(cfg["course_id"], parsed.selected_filter, student.name)
    obs = database.record_student_observation(student_key, parsed, student)

    if cfg["notifications_enabled"] and not obs["is_first_observation"] and not fetch_meta["from_cache"]:
        newly = obs["newly_solved"]
        prev = obs["previous_snapshot"]
        if newly:
            titles = ", ".join(t["name"] for t in newly[:3])
            suffix = f" (+ ещё {len(newly) - 3})" if len(newly) > 3 else ""
            _send_notification("Новая решённая задача!", f"{titles}{suffix}")
        elif prev and prev["place_str"] != student.place:
            _send_notification(
                "Обновление рейтинга",
                f"{student.name}: место #{student.place} ({student.official_score} б.)",
            )

    history_start = database.get_student_history_start(student_key) or meta_rows.get("history_start_date", "")
    solved_tasks = database.get_tracked_solved_tasks(student_key)
    events = database.get_submission_events(student_key)
    snapshots = database.get_snapshots(student_key)

    personal_rating = build_personal_rating(parsed, student)
    streak = compute_win_streak(solved_tasks, events, history_start)
    daily_counts = {d["date"]: d["solved_count"] for d in streak["daily_history"]}
    heatmap = build_activity_heatmap(
        solved_tasks=solved_tasks,
        submission_events=events,
        history_start_date=history_start,
        period=active_period,
        thresholds=cfg["heatmap_thresholds"],
        total_solved_all_time=student.total_solved,
    )
    tasks = build_task_analytics(parsed, student, sort_by=sort_by, sort_desc=sort_desc)
    leaderboard = build_leaderboard(parsed, student)
    dynamics = build_progress_dynamics(snapshots, daily_counts)

    base_meta["history_start_date"] = history_start
    base_meta["filters"] = parsed.filters
    base_meta["student_key"] = student_key

    return {
        "ok": True,
        "setup_required": False,
        "student_found": True,
        "error": fetch_meta["error"],
        "offline": fetch_meta["offline"],
        "from_cache": fetch_meta["from_cache"],
        "updated_at_hhmm": fetch_meta["updated_at_hhmm"],
        "updated_at_iso": fetch_meta["updated_at_iso"],
        "personal": personal_rating,
        "streak": streak,
        "heatmap": heatmap,
        "tasks": tasks,
        "leaderboard": leaderboard,
        "dynamics": dynamics,
        "settings": cfg,
        "meta": base_meta,
    }


def confirm_student(
    course_id: str,
    filter_tag: str,
    student_name: str,
    db: TrackerDatabase | None = None,
    config_path: Path | None = None,
) -> dict[str, Any]:
    """Save student selection and immediately record baseline and return full state."""
    save_config(
        {
            "course_id": course_id.strip(),
            "filter_tag": (filter_tag or course_id).strip(),
            "student_name": student_name.strip(),
        },
        config_path=config_path,
    )
    return build_full_state(db=db, config_path=config_path, force=False)
