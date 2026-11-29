"""Win Streak engine tracking consecutive active calendar days in local timezone."""

from __future__ import annotations

from collections import defaultdict
from datetime import date, datetime, timedelta
from typing import Any


def compute_win_streak(
    solved_tasks: list[dict[str, Any]],
    submission_events: list[dict[str, Any]],
    history_start_date: str | None,
    today: date | None = None,
) -> dict[str, Any]:
    """Compute win streak and daily solve history from tracked solved tasks.

    Rules:
    - Only tasks with an authentic `solved_date` (tracked since installation, `is_baseline == 0`)
      count toward daily streak history. Baseline tasks solved prior to install have no
      invented dates.
    - A day is active if at least 1 unique task was solved on that local calendar day.
    - Current streak counts consecutive active days up to `today` (or up to yesterday if
      today hasn't ended yet, flagged via `solved_today = False` / `at_risk = True`).
      Wait: if `today` has 0 solves and yesterday had 0 solves, current_streak = 0.
    """
    current_date = today or datetime.now().astimezone().date()
    today_iso = current_date.isoformat()
    yesterday_iso = (current_date - timedelta(days=1)).isoformat()

    tasks_by_day: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for item in solved_tasks:
        s_date = item.get("solved_date")
        if s_date and not item.get("is_baseline"):
            tasks_by_day[str(s_date)].append(item)

    events_by_day: dict[str, int] = defaultdict(int)
    points_by_day: dict[str, int] = defaultdict(int)
    for ev in submission_events:
        e_date = str(ev.get("event_date") or "")
        if e_date:
            events_by_day[e_date] += 1
            points_by_day[e_date] += int(ev.get("delta_score") or 0)

    active_dates = sorted(tasks_by_day.keys())
    active_set = {date.fromisoformat(d) for d in active_dates}

    # Build contiguous streak segments
    streaks: list[dict[str, Any]] = []
    if active_set:
        sorted_days = sorted(active_set)
        run_start = sorted_days[0]
        run_prev = sorted_days[0]
        for day in sorted_days[1:]:
            if day == run_prev + timedelta(days=1):
                run_prev = day
            else:
                streaks.append(
                    {
                        "start": run_start.isoformat(),
                        "end": run_prev.isoformat(),
                        "length": (run_prev - run_start).days + 1,
                    }
                )
                run_start = day
                run_prev = day
        streaks.append(
            {
                "start": run_start.isoformat(),
                "end": run_prev.isoformat(),
                "length": (run_prev - run_start).days + 1,
            }
        )

    solved_today = current_date in active_set
    yesterday = current_date - timedelta(days=1)

    current_streak = 0
    at_risk = False
    if solved_today:
        cursor = current_date
        while cursor in active_set:
            current_streak += 1
            cursor -= timedelta(days=1)
    elif yesterday in active_set:
        # Yesterday was active and today is still in progress: show pending streak + at_risk
        cursor = yesterday
        while cursor in active_set:
            current_streak += 1
            cursor -= timedelta(days=1)
        at_risk = True

    max_streak = max((s["length"] for s in streaks), default=0)
    avg_streak = round(sum(s["length"] for s in streaks) / len(streaks), 1) if streaks else 0.0

    daily_history = [
        {
            "date": d,
            "solved_count": len(tasks_by_day[d]),
            "events_count": events_by_day.get(d, len(tasks_by_day[d])),
            "points_gained": points_by_day.get(d, sum(int(t.get("score") or 0) for t in tasks_by_day[d])),
            "tasks": [
                {
                    "task_id": t["task_id"],
                    "title": f"{t['task_short']}. {t['task_name']}",
                    "contest_name": t["contest_name"],
                    "score": int(t["score"]),
                    "status": t["status"],
                }
                for t in tasks_by_day[d]
            ],
        }
        for d in reversed(active_dates)
    ]

    start_label = history_start_date or today_iso
    return {
        "current_streak": current_streak,
        "max_streak": max_streak,
        "active_days": len(active_dates),
        "avg_streak": avg_streak,
        "solved_today": solved_today,
        "at_risk": at_risk,
        "today_solved": len(tasks_by_day.get(today_iso, [])),
        "yesterday_solved": len(tasks_by_day.get(yesterday_iso, [])),
        "history_start_date": start_label,
        "history_note": (
            f"Достоверная история активности собирается с {start_label} "
            "(публичный API AlgoCourses не хранит даты прошлых посылок)."
        ),
        "daily_history": daily_history,
    }
