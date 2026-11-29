"""Statistics engine for personal rating, leaderboard, task analytics, and progress dynamics."""

from __future__ import annotations

from typing import Any

from parser import ParsedProblem, ParsedStandings, ParsedStudent


def _difficulty_meta(solve_pct: float) -> tuple[float, str]:
    """Return (difficulty_0_to_100, russian_label) where lower solve % means harder."""
    difficulty = round(max(0.0, min(100.0, 100.0 - solve_pct)), 1)
    if solve_pct >= 65.0:
        return difficulty, "Лёгкая"
    if solve_pct >= 35.0:
        return difficulty, "Средняя"
    if solve_pct >= 15.0:
        return difficulty, "Сложная"
    return difficulty, "Очень сложная"


def _compute_task_ranks(
    problem: ParsedProblem,
    students: list[ParsedStudent],
    target_student: ParsedStudent,
) -> tuple[str, int, int]:
    """Compute user's rank range on a single problem among participants with confirmed data.

    Returns (rank_display, rank_min, participants_with_data).
    For ACM: official_score (1 in-contest) > best_score (1 upsolved) > 0.
    For OI: best_score descending.
    """
    scored: list[tuple[str, tuple[int, int]]] = []
    for st in students:
        res = st.tasks.get(problem.task_id)
        if res is None or not res.has_data:
            continue
        if problem.is_acm:
            key = (1 if res.solved_in_contest else 0, 1 if res.is_solved else 0)
        else:
            key = (res.official_score, res.best_score)
        scored.append((st.name, key))

    if not scored:
        return "—", 0, 0

    target_res = target_student.tasks.get(problem.task_id)
    if target_res is None or not target_res.has_data:
        return "—", 0, len(scored)

    if problem.is_acm:
        target_key = (1 if target_res.solved_in_contest else 0, 1 if target_res.is_solved else 0)
    else:
        target_key = (target_res.official_score, target_res.best_score)

    strictly_better = sum(1 for _, k in scored if k > target_key)
    tied = sum(1 for _, k in scored if k == target_key)
    r_min = strictly_better + 1
    r_max = strictly_better + tied
    display = str(r_min) if r_min == r_max else f"{r_min}-{r_max}"
    return display, r_min, len(scored)


def build_personal_rating(
    standings: ParsedStandings,
    student: ParsedStudent,
) -> dict[str, Any]:
    """Compute personal rating metrics respecting AlgoCourses tie rules."""
    students = standings.students
    total = len(students)

    above_students = [s for s in students if s.official_score > student.official_score]
    below_students = [s for s in students if s.official_score < student.official_score]
    tied_count = sum(1 for s in students if s.official_score == student.official_score) - 1

    participants_above = len(above_students)
    participants_below = len(below_students)

    nearest_above = min(above_students, key=lambda s: s.official_score) if above_students else None
    nearest_below = max(below_students, key=lambda s: s.official_score) if below_students else None

    gap_to_above = (
        nearest_above.official_score - student.official_score if nearest_above is not None else None
    )
    lead_over_below = (
        student.official_score - nearest_below.official_score if nearest_below is not None else None
    )

    return {
        "name": student.name,
        "course_id": standings.course_id,
        "selected_filter": standings.selected_filter,
        "place": student.place,
        "rank_min": student.rank_min,
        "rank_max": student.rank_max,
        "total_participants": total,
        "participants_above": participants_above,
        "participants_tied": max(0, tied_count),
        "participants_below": participants_below,
        "official_score": student.official_score,
        "total_solved": student.total_solved,
        "in_contest_solved": student.in_contest_solved,
        "upsolving_solved": student.upsolving_solved,
        "total_problems": len(standings.problems),
        "gap_to_above": gap_to_above,
        "above_name": nearest_above.name if nearest_above is not None else "",
        "above_score": nearest_above.official_score if nearest_above is not None else None,
        "lead_over_below": lead_over_below,
        "below_name": nearest_below.name if nearest_below is not None else "",
        "below_score": nearest_below.official_score if nearest_below is not None else None,
        "contest_scores": student.contest_scores,
    }


def build_task_analytics(
    standings: ParsedStandings,
    student: ParsedStudent,
    sort_by: str = "number",
    sort_desc: bool = False,
) -> list[dict[str, Any]]:
    """Compute per-problem statistics across all participants in the table."""
    students = standings.students
    total_table = len(students)
    items: list[dict[str, Any]] = []

    for prob in standings.problems:
        with_data = 0
        solved_any = 0
        solved_in_contest = 0

        for st in students:
            res = st.tasks.get(prob.task_id)
            if res is None or not res.has_data:
                continue
            with_data += 1
            if res.is_solved:
                solved_any += 1
            if res.solved_in_contest:
                solved_in_contest += 1

        # Denominator rule: use participants in table with confirmed data when computing
        # active solve rate, and also expose table-wide percentage cleanly.
        solve_pct_active = round((solved_any / with_data) * 100.0, 1) if with_data > 0 else 0.0
        solve_pct_table = round((solved_any / total_table) * 100.0, 1) if total_table > 0 else 0.0
        difficulty_val, difficulty_label = _difficulty_meta(solve_pct_active)

        user_res = student.tasks.get(prob.task_id)
        user_rank_str, user_rank_num, _ = _compute_task_ranks(prob, students, student)

        status_labels = {
            "solved": "Решена",
            "upsolved": "Дорешана",
            "partial": "Частично",
            "attempted": "Не решена",
            "unattempted": "Не решена",
            "no_data": "Нет данных",
        }
        status_code = user_res.status if user_res else "no_data"

        items.append(
            {
                "task_id": prob.task_id,
                "global_index": prob.global_index,
                "contest_id": prob.contest_id,
                "contest_name": prob.contest_name,
                "short": prob.short,
                "long": prob.long,
                "is_acm": prob.is_acm,
                "max_score": prob.max_score,
                "user_score": user_res.best_score if (user_res and user_res.has_data) else None,
                "user_official_score": user_res.official_score if (user_res and user_res.has_data) else None,
                "has_data": user_res.has_data if user_res else False,
                "is_solved": user_res.is_solved if user_res else False,
                "status": status_code,
                "status_label": status_labels.get(status_code, "Нет данных"),
                "attempts": user_res.attempts if user_res else 0,
                "solved_count": solved_any,
                "solved_in_contest_count": solved_in_contest,
                "participants_with_data": with_data,
                "total_participants": total_table,
                "solved_pct": solve_pct_active,
                "solved_pct_table": solve_pct_table,
                "difficulty": difficulty_val,
                "difficulty_label": difficulty_label,
                "user_task_rank": user_rank_str,
                "user_task_rank_num": user_rank_num,
                "lesson_date": prob.lesson_date,
                "deadline": prob.deadline,
            }
        )

    if sort_by == "difficulty":
        items.sort(key=lambda x: (x["difficulty"], -x["global_index"]), reverse=not sort_desc)
    elif sort_by == "solve_pct":
        items.sort(key=lambda x: (x["solved_pct"], -x["global_index"]), reverse=sort_desc)
    elif sort_by == "user_score":
        items.sort(
            key=lambda x: (
                x["user_score"] if x["user_score"] is not None else -1,
                x["is_solved"],
                -x["global_index"],
            ),
            reverse=not sort_desc,
        )
    else:  # "number"
        items.sort(key=lambda x: x["global_index"], reverse=sort_desc)

    return items


def build_leaderboard(
    standings: ParsedStandings,
    target_student: ParsedStudent,
) -> dict[str, Any]:
    """Build full leaderboard table with highlighted target student and contest/task breakdown."""
    target_norm = target_student.name.strip().casefold()
    rows: list[dict[str, Any]] = []

    for st in standings.students:
        task_cells: list[dict[str, Any]] = []
        for prob in standings.problems:
            res = st.tasks.get(prob.task_id)
            if res is None or not res.has_data:
                task_cells.append({"s": "·", "v": None, "st": "no_data"})
            elif prob.is_acm:
                if res.solved_in_contest:
                    pen = f"+{res.attempts - 1}" if res.attempts > 1 else "+"
                    task_cells.append({"s": pen, "v": 1, "st": "solved"})
                elif res.solved_upsolving:
                    pen = f"+{res.attempts - 1}" if res.attempts > 1 else "+"
                    task_cells.append({"s": f"{pen}д", "v": 1, "st": "upsolved"})
                elif res.attempts > 0:
                    task_cells.append({"s": f"-{res.attempts}", "v": 0, "st": "attempted"})
                else:
                    task_cells.append({"s": "·", "v": 0, "st": "unattempted"})
            else:
                if res.status == "unattempted":
                    task_cells.append({"s": "·", "v": None, "st": "unattempted"})
                else:
                    task_cells.append({"s": str(res.best_score), "v": res.best_score, "st": res.status})

        rows.append(
            {
                "place": st.place,
                "rank_min": st.rank_min,
                "rank_max": st.rank_max,
                "name": st.name,
                "score": st.official_score,
                "total_solved": st.total_solved,
                "is_user": st.name.strip().casefold() == target_norm,
                "contest_scores": st.contest_scores,
                "task_cells": task_cells,
            }
        )

    return {
        "contests": standings.contests,
        "problems": [
            {
                "task_id": p.task_id,
                "short": p.short,
                "long": p.long,
                "contest_id": p.contest_id,
                "contest_name": p.contest_name,
            }
            for p in standings.problems
        ],
        "rows": rows,
    }


def build_progress_dynamics(
    snapshots: list[dict[str, Any]],
    daily_counts: dict[str, int],
) -> dict[str, Any]:
    """Build historical progress metrics and chart series from stored snapshots."""
    if not snapshots:
        return {
            "has_enough_history": False,
            "snapshot_count": 0,
            "score_delta": 0,
            "rank_delta": 0,
            "solved_delta": 0,
            "week_score_delta": None,
            "week_rank_delta": None,
            "month_score_delta": None,
            "month_rank_delta": None,
            "points_series": [],
            "rank_series": [],
            "daily_solved_series": [],
            "message": "Недостаточно исторических снимков. Графики появятся после нескольких дней наблюдений.",
        }

    first = snapshots[0]
    latest = snapshots[-1]
    score_delta = int(latest["official_score"]) - int(first["official_score"])
    # Positive rank_delta means improved rank (rank number decreased).
    rank_delta = int(first["rank_min"]) - int(latest["rank_min"])
    solved_delta = int(latest["total_solved"]) - int(first["total_solved"])

    from datetime import date, timedelta

    latest_date = date.fromisoformat(latest["captured_date"])
    week_cutoff = (latest_date - timedelta(days=7)).isoformat()
    month_cutoff = (latest_date - timedelta(days=30)).isoformat()

    week_ref = next((s for s in reversed(snapshots) if s["captured_date"] <= week_cutoff), None)
    month_ref = next((s for s in reversed(snapshots) if s["captured_date"] <= month_cutoff), None)

    # Deduplicate snapshots by date for clean daily series (keep latest snapshot per date).
    by_date: dict[str, dict[str, Any]] = {}
    for snap in snapshots:
        by_date[snap["captured_date"]] = snap
    ordered_dates = sorted(by_date.keys())

    points_series = [
        {"date": d, "value": int(by_date[d]["official_score"])} for d in ordered_dates
    ]
    rank_series = [
        {"date": d, "value": int(by_date[d]["rank_min"]), "place": by_date[d]["place_str"]}
        for d in ordered_dates
    ]
    daily_solved_series = [
        {"date": d, "value": int(c)} for d, c in sorted(daily_counts.items())
    ]

    distinct_days = len(ordered_dates)
    has_enough = distinct_days >= 2 or len(snapshots) >= 2

    return {
        "has_enough_history": has_enough,
        "snapshot_count": len(snapshots),
        "distinct_days": distinct_days,
        "score_delta": score_delta,
        "rank_delta": rank_delta,
        "solved_delta": solved_delta,
        "week_score_delta": (int(latest["official_score"]) - int(week_ref["official_score"])) if week_ref else None,
        "week_rank_delta": (int(week_ref["rank_min"]) - int(latest["rank_min"])) if week_ref else None,
        "month_score_delta": (int(latest["official_score"]) - int(month_ref["official_score"])) if month_ref else None,
        "month_rank_delta": (int(month_ref["rank_min"]) - int(latest["rank_min"])) if month_ref else None,
        "points_series": points_series,
        "rank_series": rank_series,
        "daily_solved_series": daily_solved_series,
        "message": (
            ""
            if has_enough
            else "История только начала собираться — графики динамики появятся по мере накопления снимков за разные дни."
        ),
    }
