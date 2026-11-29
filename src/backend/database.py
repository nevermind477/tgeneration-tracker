"""SQLite storage, settings management, and offline cache for T-Generation Tracker."""

from __future__ import annotations

import json
import os
import sqlite3
import tempfile
from contextlib import contextmanager
from datetime import datetime
from pathlib import Path
from typing import Any, Iterator

from parser import ParsedProblem, ParsedStandings, ParsedStudent

DEFAULT_THRESHOLDS = [1, 2, 4, 6]  # levels 1..4 (>=1, >=2, >=4, >=6)

DEFAULT_CONFIG: dict[str, Any] = {
    "student_name": "",
    "course_id": "c2026",
    "filter_tag": "c2026",
    "refresh_interval_minutes": 15,
    "heatmap_thresholds": list(DEFAULT_THRESHOLDS),
    "notifications_enabled": True,
    "default_view_mode": "compact",  # "compact" | "expanded"
    "heatmap_period": "6m",  # "3m" | "6m" | "1y" | "all"
}


def get_config_dir() -> Path:
    base = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
    return base / "tgeneration-tracker"


def get_data_dir() -> Path:
    base = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local" / "share")
    return base / "tgeneration-tracker"


def get_config_path() -> Path:
    return get_config_dir() / "config.json"


def get_db_path() -> Path:
    return get_data_dir() / "tracker.db"


def make_student_key(course_id: str, filter_tag: str, student_name: str) -> str:
    return f"{course_id.strip()}:{filter_tag.strip()}:{student_name.strip().casefold()}"


def _atomic_write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=f".{path.name}.", dir=str(path.parent))
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            handle.write(text)
        os.replace(tmp_name, path)
    except Exception:
        if os.path.exists(tmp_name):
            os.unlink(tmp_name)
        raise


def load_config(config_path: Path | None = None) -> dict[str, Any]:
    path = config_path or get_config_path()
    cfg = dict(DEFAULT_CONFIG)
    cfg["heatmap_thresholds"] = list(DEFAULT_THRESHOLDS)
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
        if isinstance(raw, dict):
            for key in DEFAULT_CONFIG:
                if key in raw and raw[key] is not None:
                    cfg[key] = raw[key]
    except (OSError, json.JSONDecodeError):
        pass

    # Sanitize fields
    cfg["student_name"] = str(cfg.get("student_name") or "").strip()
    cfg["course_id"] = str(cfg.get("course_id") or "c2026").strip() or "c2026"
    cfg["filter_tag"] = str(cfg.get("filter_tag") or cfg["course_id"]).strip() or cfg["course_id"]
    try:
        interval = int(cfg.get("refresh_interval_minutes", 15))
    except (TypeError, ValueError):
        interval = 15
    cfg["refresh_interval_minutes"] = max(1, min(1440, interval))
    cfg["notifications_enabled"] = bool(cfg.get("notifications_enabled", True))
    cfg["default_view_mode"] = (
        cfg.get("default_view_mode") if cfg.get("default_view_mode") in ("compact", "expanded") else "compact"
    )
    cfg["heatmap_period"] = (
        cfg.get("heatmap_period") if cfg.get("heatmap_period") in ("3m", "6m", "1y", "all") else "6m"
    )
    cfg["heatmap_thresholds"] = sanitize_thresholds(cfg.get("heatmap_thresholds"))
    return cfg


def sanitize_thresholds(raw: Any) -> list[int]:
    if not isinstance(raw, list) or len(raw) != 4:
        return list(DEFAULT_THRESHOLDS)
    try:
        vals = [max(1, int(x)) for x in raw]
    except (TypeError, ValueError):
        return list(DEFAULT_THRESHOLDS)
    for idx in range(1, 4):
        if vals[idx] <= vals[idx - 1]:
            vals[idx] = vals[idx - 1] + 1
    return vals


def save_config(updates: dict[str, Any], config_path: Path | None = None) -> dict[str, Any]:
    path = config_path or get_config_path()
    current = load_config(path)
    merged = {**current, **updates}
    _atomic_write_text(path, json.dumps(merged, ensure_ascii=False, indent=2) + "\n")
    return load_config(path)


class TrackerDatabase:
    """SQLite database managing solved tasks, activity events, snapshots, and cache."""

    def __init__(self, db_path: Path | None = None) -> None:
        self.db_path = db_path or get_db_path()
        self.db_path.parent.mkdir(parents=True, exist_ok=True)
        self._init_schema()

    @contextmanager
    def _connect(self) -> Iterator[sqlite3.Connection]:
        conn = sqlite3.connect(str(self.db_path), timeout=10.0)
        conn.row_factory = sqlite3.Row
        try:
            conn.execute("PRAGMA journal_mode=WAL;")
            conn.execute("PRAGMA synchronous=NORMAL;")
            yield conn
            conn.commit()
        finally:
            conn.close()

    def _init_schema(self) -> None:
        now_dt = datetime.now().astimezone()
        now_iso = now_dt.isoformat(timespec="seconds")
        today_str = now_dt.date().isoformat()
        with self._connect() as conn:
            conn.executescript(
                """
                CREATE TABLE IF NOT EXISTS meta (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS solved_tasks (
                    student_key TEXT NOT NULL,
                    task_id TEXT NOT NULL,
                    contest_id INTEGER NOT NULL,
                    contest_name TEXT NOT NULL,
                    task_short TEXT NOT NULL,
                    task_name TEXT NOT NULL,
                    score INTEGER NOT NULL,
                    max_score INTEGER NOT NULL,
                    status TEXT NOT NULL,
                    solved_date TEXT,
                    solved_at TEXT,
                    is_baseline INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (student_key, task_id)
                );
                CREATE TABLE IF NOT EXISTS submission_events (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    student_key TEXT NOT NULL,
                    task_id TEXT NOT NULL,
                    task_name TEXT NOT NULL,
                    event_date TEXT NOT NULL,
                    event_at TEXT NOT NULL,
                    delta_score INTEGER NOT NULL,
                    event_type TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS snapshots (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    student_key TEXT NOT NULL,
                    captured_at TEXT NOT NULL,
                    captured_date TEXT NOT NULL,
                    place_str TEXT NOT NULL,
                    rank_min INTEGER NOT NULL,
                    rank_max INTEGER NOT NULL,
                    total_participants INTEGER NOT NULL,
                    official_score INTEGER NOT NULL,
                    total_solved INTEGER NOT NULL,
                    in_contest_solved INTEGER NOT NULL,
                    upsolving_solved INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS standings_cache (
                    cache_key TEXT PRIMARY KEY,
                    course_id TEXT NOT NULL,
                    filter_tag TEXT NOT NULL,
                    fetched_at REAL NOT NULL,
                    updated_at_iso TEXT NOT NULL,
                    payload_json TEXT NOT NULL,
                    course_meta_json TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS courses_cache (
                    id TEXT PRIMARY KEY,
                    payload_json TEXT NOT NULL,
                    updated_at_iso TEXT NOT NULL
                );
                """
            )
            conn.execute("INSERT OR IGNORE INTO meta (key, value) VALUES ('first_run_at', ?)", (now_iso,))
            conn.execute("INSERT OR IGNORE INTO meta (key, value) VALUES ('history_start_date', ?)", (today_str,))

    def get_meta(self) -> dict[str, str]:
        with self._connect() as conn:
            rows = conn.execute("SELECT key, value FROM meta").fetchall()
            return {str(r["key"]): str(r["value"]) for r in rows}

    def get_student_history_start(self, student_key: str) -> str | None:
        with self._connect() as conn:
            row = conn.execute(
                "SELECT value FROM meta WHERE key = ?",
                (f"history_start:{student_key}",),
            ).fetchone()
            return str(row["value"]) if row else None

    def save_courses_cache(self, courses: list[dict[str, str]]) -> None:
        now_iso = datetime.now().astimezone().isoformat(timespec="seconds")
        with self._connect() as conn:
            conn.execute(
                """
                INSERT INTO courses_cache (id, payload_json, updated_at_iso)
                VALUES ('courses', ?, ?)
                ON CONFLICT(id) DO UPDATE SET payload_json=excluded.payload_json, updated_at_iso=excluded.updated_at_iso
                """,
                (json.dumps(courses, ensure_ascii=False), now_iso),
            )

    def load_courses_cache(self) -> list[dict[str, str]] | None:
        with self._connect() as conn:
            row = conn.execute("SELECT payload_json FROM courses_cache WHERE id = 'courses'").fetchone()
            if not row:
                return None
            try:
                data = json.loads(row["payload_json"])
                return data if isinstance(data, list) else None
            except json.JSONDecodeError:
                return None

    def save_standings_cache(
        self,
        course_id: str,
        filter_tag: str,
        fetched_at: float,
        payload: dict[str, Any],
        course_meta: dict[str, dict[str, str]],
    ) -> None:
        cache_key = f"{course_id}:{filter_tag}"
        updated_iso = datetime.fromtimestamp(fetched_at).astimezone().isoformat(timespec="seconds")
        with self._connect() as conn:
            conn.execute(
                """
                INSERT INTO standings_cache (cache_key, course_id, filter_tag, fetched_at, updated_at_iso, payload_json, course_meta_json)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(cache_key) DO UPDATE SET
                    fetched_at=excluded.fetched_at,
                    updated_at_iso=excluded.updated_at_iso,
                    payload_json=excluded.payload_json,
                    course_meta_json=excluded.course_meta_json
                """,
                (
                    cache_key,
                    course_id,
                    filter_tag,
                    fetched_at,
                    updated_iso,
                    json.dumps(payload, ensure_ascii=False),
                    json.dumps(course_meta, ensure_ascii=False),
                ),
            )

    def load_standings_cache(self, course_id: str, filter_tag: str) -> dict[str, Any] | None:
        cache_key = f"{course_id}:{filter_tag}"
        with self._connect() as conn:
            row = conn.execute(
                "SELECT fetched_at, updated_at_iso, payload_json, course_meta_json FROM standings_cache WHERE cache_key = ?",
                (cache_key,),
            ).fetchone()
            if not row:
                return None
            try:
                return {
                    "fetched_at": float(row["fetched_at"]),
                    "updated_at_iso": str(row["updated_at_iso"]),
                    "payload": json.loads(row["payload_json"]),
                    "course_meta": json.loads(row["course_meta_json"]),
                }
            except json.JSONDecodeError:
                return None

    def clear_cache(self) -> None:
        with self._connect() as conn:
            conn.execute("DELETE FROM standings_cache")
            conn.execute("DELETE FROM courses_cache")

    def record_student_observation(
        self,
        student_key: str,
        standings: ParsedStandings,
        student: ParsedStudent,
        now_dt: datetime | None = None,
    ) -> dict[str, Any]:
        """Record a standings observation for a tracked student.

        - On the very first observation for `student_key`, currently-solved tasks are
          saved with `is_baseline = 1` and `solved_date = NULL` (never invented backwards).
        - On subsequent observations, any newly solved task (or task newly gaining points)
          is recorded with the current local calendar date and logged in `submission_events`,
          preventing duplicate counting of the same task across repeated refreshes.
        """
        dt = now_dt.astimezone() if now_dt else datetime.now().astimezone()
        now_iso = dt.isoformat(timespec="seconds")
        today_str = dt.date().isoformat()
        problem_map: dict[str, ParsedProblem] = {p.task_id: p for p in standings.problems}

        newly_solved: list[dict[str, Any]] = []
        previous_snapshot: dict[str, Any] | None = None

        with self._connect() as conn:
            has_baseline = conn.execute(
                "SELECT value FROM meta WHERE key = ?",
                (f"history_start:{student_key}",),
            ).fetchone()
            is_first_observation = has_baseline is None

            if is_first_observation:
                conn.execute(
                    "INSERT INTO meta (key, value) VALUES (?, ?)",
                    (f"history_start:{student_key}", today_str),
                )
                conn.execute(
                    "INSERT OR REPLACE INTO meta (key, value) VALUES ('history_start_date', ?)",
                    (today_str,),
                )

            prev_row = conn.execute(
                """
                SELECT place_str, rank_min, official_score, total_solved
                FROM snapshots WHERE student_key = ? ORDER BY id DESC LIMIT 1
                """,
                (student_key,),
            ).fetchone()
            if prev_row:
                previous_snapshot = dict(prev_row)

            existing_rows = conn.execute(
                "SELECT task_id, score, status, is_baseline, solved_date FROM solved_tasks WHERE student_key = ?",
                (student_key,),
            ).fetchall()
            existing_map = {str(r["task_id"]): dict(r) for r in existing_rows}

            for task_id, res in student.tasks.items():
                prob = problem_map.get(task_id)
                if prob is None or not res.has_data:
                    continue
                if not res.is_solved and res.best_score <= 0:
                    continue

                prev = existing_map.get(task_id)
                if prev is None:
                    # Never seen as solved/scored before
                    if is_first_observation:
                        if res.is_solved or res.best_score > 0:
                            conn.execute(
                                """
                                INSERT INTO solved_tasks
                                (student_key, task_id, contest_id, contest_name, task_short, task_name,
                                 score, max_score, status, solved_date, solved_at, is_baseline)
                                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, NULL, NULL, 1)
                                """,
                                (
                                    student_key,
                                    task_id,
                                    prob.contest_id,
                                    prob.contest_name,
                                    prob.short,
                                    prob.long,
                                    res.best_score,
                                    prob.max_score,
                                    res.status,
                                ),
                            )
                    else:
                        # Newly solved or newly scored after baseline!
                        solved_date = today_str if res.is_solved else None
                        solved_at = now_iso if res.is_solved else None
                        conn.execute(
                            """
                            INSERT INTO solved_tasks
                            (student_key, task_id, contest_id, contest_name, task_short, task_name,
                             score, max_score, status, solved_date, solved_at, is_baseline)
                            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)
                            """,
                            (
                                student_key,
                                task_id,
                                prob.contest_id,
                                prob.contest_name,
                                prob.short,
                                prob.long,
                                res.best_score,
                                prob.max_score,
                                res.status,
                                solved_date,
                                solved_at,
                            ),
                        )
                        conn.execute(
                            """
                            INSERT INTO submission_events
                            (student_key, task_id, task_name, event_date, event_at, delta_score, event_type)
                            VALUES (?, ?, ?, ?, ?, ?, ?)
                            """,
                            (
                                student_key,
                                task_id,
                                f"{prob.contest_name}: {prob.short}. {prob.long}",
                                today_str,
                                now_iso,
                                res.best_score,
                                "solve" if res.is_solved else "partial",
                            ),
                        )
                        if res.is_solved:
                            newly_solved.append(
                                {
                                    "task_id": task_id,
                                    "name": f"{prob.short}. {prob.long}",
                                    "contest": prob.contest_name,
                                    "score": res.best_score,
                                }
                            )
                else:
                    # Already recorded before: only update if score improved or transitioned to solved
                    old_score = int(prev["score"])
                    was_solved = prev["status"] in ("solved", "upsolved")
                    if res.best_score > old_score or (res.is_solved and not was_solved):
                        delta = max(0, res.best_score - old_score)
                        # Only stamp solved_date if it wasn't already stamped as baseline/solved
                        new_solved_date = prev["solved_date"] or (today_str if res.is_solved else None)
                        new_is_baseline = int(prev["is_baseline"]) if (was_solved or is_first_observation) else 0
                        conn.execute(
                            """
                            UPDATE solved_tasks
                            SET score = ?, status = ?, solved_date = COALESCE(solved_date, ?),
                                solved_at = COALESCE(solved_at, ?), is_baseline = ?
                            WHERE student_key = ? AND task_id = ?
                            """,
                            (
                                res.best_score,
                                res.status,
                                new_solved_date,
                                now_iso if res.is_solved else None,
                                new_is_baseline,
                                student_key,
                                task_id,
                            ),
                        )
                        if not is_first_observation:
                            conn.execute(
                                """
                                INSERT INTO submission_events
                                (student_key, task_id, task_name, event_date, event_at, delta_score, event_type)
                                VALUES (?, ?, ?, ?, ?, ?, ?)
                                """,
                                (
                                    student_key,
                                    task_id,
                                    f"{prob.contest_name}: {prob.short}. {prob.long}",
                                    today_str,
                                    now_iso,
                                    delta,
                                    "solve" if (res.is_solved and not was_solved) else "improve",
                                ),
                            )
                            if res.is_solved and not was_solved:
                                newly_solved.append(
                                    {
                                        "task_id": task_id,
                                        "name": f"{prob.short}. {prob.long}",
                                        "contest": prob.contest_name,
                                        "score": res.best_score,
                                    }
                                )

            # Save snapshot if first of the day OR values changed since latest snapshot.
            last_snap = conn.execute(
                """
                SELECT captured_date, place_str, official_score, total_solved, in_contest_solved, upsolving_solved
                FROM snapshots WHERE student_key = ? ORDER BY id DESC LIMIT 1
                """,
                (student_key,),
            ).fetchone()

            should_insert_snapshot = last_snap is None or (
                last_snap["captured_date"] != today_str
                or last_snap["place_str"] != student.place
                or int(last_snap["official_score"]) != student.official_score
                or int(last_snap["total_solved"]) != student.total_solved
            )
            if should_insert_snapshot:
                conn.execute(
                    """
                    INSERT INTO snapshots
                    (student_key, captured_at, captured_date, place_str, rank_min, rank_max,
                     total_participants, official_score, total_solved, in_contest_solved, upsolving_solved)
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                    """,
                    (
                        student_key,
                        now_iso,
                        today_str,
                        student.place,
                        student.rank_min,
                        student.rank_max,
                        len(standings.students),
                        student.official_score,
                        student.total_solved,
                        student.in_contest_solved,
                        student.upsolving_solved,
                    ),
                )

        return {
            "is_first_observation": is_first_observation,
            "newly_solved": newly_solved,
            "previous_snapshot": previous_snapshot,
        }

    def get_snapshots(self, student_key: str) -> list[dict[str, Any]]:
        with self._connect() as conn:
            rows = conn.execute(
                "SELECT * FROM snapshots WHERE student_key = ? ORDER BY id ASC",
                (student_key,),
            ).fetchall()
            return [dict(r) for r in rows]

    def get_tracked_solved_tasks(self, student_key: str) -> list[dict[str, Any]]:
        """Return unique solved tasks (both baseline and tracked with dates)."""
        with self._connect() as conn:
            rows = conn.execute(
                """
                SELECT task_id, contest_id, contest_name, task_short, task_name,
                       score, max_score, status, solved_date, solved_at, is_baseline
                FROM solved_tasks
                WHERE student_key = ? AND status IN ('solved', 'upsolved')
                ORDER BY solved_date ASC, contest_id ASC, task_short ASC
                """,
                (student_key,),
            ).fetchall()
            return [dict(r) for r in rows]

    def get_submission_events(self, student_key: str) -> list[dict[str, Any]]:
        with self._connect() as conn:
            rows = conn.execute(
                """
                SELECT task_id, task_name, event_date, event_at, delta_score, event_type
                FROM submission_events
                WHERE student_key = ?
                ORDER BY id ASC
                """,
                (student_key,),
            ).fetchall()
            return [dict(r) for r in rows]
