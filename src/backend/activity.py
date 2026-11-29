"""GitHub-style Activity Heatmap builder with configurable intensity thresholds."""

from __future__ import annotations

from collections import defaultdict
from datetime import date, datetime, timedelta
from typing import Any

from database import sanitize_thresholds

MONTH_NAMES_RU = [
    "Янв", "Фев", "Мар", "Апр", "Май", "Июн",
    "Июл", "Авг", "Сен", "Окт", "Ноя", "Дек",
]
WEEKDAY_NAMES_RU = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"]


def intensity_level(count: int, thresholds: list[int]) -> int:
    """Map daily solved count to intensity level 0..4 using configured thresholds."""
    if count <= 0:
        return 0
    t1, t2, t3, t4 = sanitize_thresholds(thresholds)
    if count >= t4:
        return 4
    if count >= t3:
        return 3
    if count >= t2:
        return 2
    if count >= t1:
        return 1
    return 0


def build_activity_heatmap(
    solved_tasks: list[dict[str, Any]],
    submission_events: list[dict[str, Any]],
    history_start_date: str | None,
    period: str = "6m",
    thresholds: list[int] | None = None,
    total_solved_all_time: int | None = None,
    today: date | None = None,
) -> dict[str, Any]:
    """Build week-column x 7-row GitHub-style activity heatmap and summary stats."""
    thresh = sanitize_thresholds(thresholds)
    current_date = today or datetime.now().astimezone().date()

    tasks_by_day: dict[str, list[dict[str, Any]]] = defaultdict(list)
    tracked_unique_count = 0
    for item in solved_tasks:
        s_date = item.get("solved_date")
        if s_date and not item.get("is_baseline"):
            tasks_by_day[str(s_date)].append(item)
            tracked_unique_count += 1

    events_by_day: dict[str, int] = defaultdict(int)
    points_by_day: dict[str, int] = defaultdict(int)
    for ev in submission_events:
        e_date = str(ev.get("event_date") or "")
        if e_date:
            events_by_day[e_date] += 1
            points_by_day[e_date] += int(ev.get("delta_score") or 0)

    # Determine start date from period
    if period == "3m":
        raw_start = current_date - timedelta(days=90)
    elif period == "1y":
        raw_start = current_date - timedelta(days=364)
    elif period == "all":
        candidates = [current_date - timedelta(days=180)]
        if history_start_date:
            try:
                candidates.append(date.fromisoformat(history_start_date))
            except ValueError:
                pass
        for d_str in tasks_by_day:
            try:
                candidates.append(date.fromisoformat(d_str))
            except ValueError:
                pass
        raw_start = min(candidates)
    else:  # "6m"
        raw_start = current_date - timedelta(days=180)

    # Align start to Monday (weekday 0) and end to Sunday (weekday 6)
    grid_start = raw_start - timedelta(days=raw_start.weekday())
    grid_end = current_date + timedelta(days=(6 - current_date.weekday()))

    weeks: list[dict[str, Any]] = []
    month_labels: list[dict[str, Any]] = []
    last_labeled_month = -1

    cursor = grid_start
    week_idx = 0
    while cursor <= grid_end:
        days_col: list[dict[str, Any]] = []
        col_first_in_range: date | None = None
        for row_idx in range(7):
            d = cursor + timedelta(days=row_idx)
            d_iso = d.isoformat()
            in_range = raw_start <= d <= current_date
            if in_range and col_first_in_range is None:
                col_first_in_range = d

            day_tasks = tasks_by_day.get(d_iso, []) if d <= current_date else []
            count = len(day_tasks)
            pts = points_by_day.get(d_iso, sum(int(t.get("score") or 0) for t in day_tasks))
            ev_count = events_by_day.get(d_iso, count)
            lvl = intensity_level(count, thresh) if d <= current_date else 0

            days_col.append(
                {
                    "date": d_iso,
                    "weekday": row_idx,
                    "weekday_label": WEEKDAY_NAMES_RU[row_idx],
                    "in_range": in_range,
                    "is_future": d > current_date,
                    "is_today": d == current_date,
                    "count": count,
                    "events_count": ev_count,
                    "points": pts,
                    "level": lvl,
                    "tasks": [
                        {
                            "task_id": t["task_id"],
                            "title": f"{t['task_short']}. {t['task_name']}",
                            "contest_name": t["contest_name"],
                            "score": int(t["score"]),
                            "status": t["status"],
                        }
                        for t in day_tasks
                    ],
                }
            )

        # Label month at first week where a month begins in range
        month_label = ""
        if col_first_in_range is not None:
            for cell in days_col:
                cell_d = date.fromisoformat(cell["date"])
                if cell["in_range"] and cell_d.month != last_labeled_month:
                    if cell_d.day <= 7 or week_idx == 0:
                        month_label = MONTH_NAMES_RU[cell_d.month - 1]
                        last_labeled_month = cell_d.month
                        break
        month_labels.append({"week_index": week_idx, "label": month_label})
        weeks.append({"week_index": week_idx, "days": days_col})
        cursor += timedelta(days=7)
        week_idx += 1

    # Summary statistics over tracked calendar days
    d7 = (current_date - timedelta(days=6)).isoformat()
    d30 = (current_date - timedelta(days=29)).isoformat()
    today_iso = current_date.isoformat()

    solved_7d = sum(len(ts) for d, ts in tasks_by_day.items() if d7 <= d <= today_iso)
    solved_30d = sum(len(ts) for d, ts in tasks_by_day.items() if d30 <= d <= today_iso)
    active_days = len(tasks_by_day)
    avg_per_active = round(tracked_unique_count / active_days, 1) if active_days > 0 else 0.0

    best_day = ""
    max_per_day = 0
    for d_str, ts in sorted(tasks_by_day.items()):
        if len(ts) > max_per_day:
            max_per_day = len(ts)
            best_day = d_str

    return {
        "period": period,
        "thresholds": thresh,
        "history_start_date": history_start_date or today_iso,
        "weeks": weeks,
        "month_labels": month_labels,
        "weekday_labels": WEEKDAY_NAMES_RU,
        "legend_ranges": [
            {"level": 0, "label": "0"},
            {"level": 1, "label": f"{thresh[0]}" if thresh[1] - thresh[0] == 1 else f"{thresh[0]}-{thresh[1]-1}"},
            {"level": 2, "label": f"{thresh[1]}" if thresh[2] - thresh[1] == 1 else f"{thresh[1]}-{thresh[2]-1}"},
            {"level": 3, "label": f"{thresh[2]}" if thresh[3] - thresh[2] == 1 else f"{thresh[2]}-{thresh[3]-1}"},
            {"level": 4, "label": f"{thresh[3]}+"},
        ],
        "stats": {
            "total_solved_all_time": total_solved_all_time if total_solved_all_time is not None else len(solved_tasks),
            "tracked_solved": tracked_unique_count,
            "last_7_days": solved_7d,
            "last_30_days": solved_30d,
            "active_days": active_days,
            "avg_per_active_day": avg_per_active,
            "most_productive_day": best_day,
            "max_tasks_per_day": max_per_day,
        },
    }
