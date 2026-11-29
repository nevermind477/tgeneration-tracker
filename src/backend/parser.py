"""Parser for AlgoCourses standings payloads (ACM & OI formats)."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any


@dataclass(frozen=True)
class ParsedProblem:
    """Normalized problem definition inside a contest."""

    task_id: str
    global_index: int
    contest_id: int
    contest_name: str
    contest_index: int
    problem_index: int
    short: str
    long: str
    is_acm: bool
    max_score: int
    lesson_date: str = ""
    deadline: str = ""


@dataclass(frozen=True)
class ParsedTaskResult:
    """Normalized result for one student on one problem."""

    task_id: str
    has_data: bool  # False when contest tasks array is null (not opened / absent)
    is_solved: bool
    solved_in_contest: bool
    solved_upsolving: bool
    status: str  # "solved" | "upsolved" | "partial" | "attempted" | "unattempted" | "no_data"
    official_score: int
    best_score: int
    max_score: int
    attempts: int  # positive tries count if available, 0 otherwise
    raw_contest: int | None
    raw_upsolving: int | None


@dataclass(frozen=True)
class ParsedStudent:
    """Normalized student standings row."""

    name: str
    place: str
    rank_min: int
    rank_max: int
    official_score: int
    total_solved: int
    in_contest_solved: int
    upsolving_solved: int
    tasks: dict[str, ParsedTaskResult] = field(default_factory=dict)
    contest_scores: list[dict[str, Any]] = field(default_factory=list)


@dataclass(frozen=True)
class ParsedStandings:
    """Complete parsed standings snapshot for a parallel/filter."""

    course_id: str
    selected_filter: str
    filters: list[dict[str, str]]
    contests: list[dict[str, Any]]
    problems: list[ParsedProblem]
    students: list[ParsedStudent]


def parse_place_range(place_raw: Any, fallback_rank: int) -> tuple[str, int, int]:
    """Parse AlgoCourses place string ('1', '3-5', etc.) into (display, min, max)."""
    text = str(place_raw or "").strip()
    if not text:
        return str(fallback_rank), fallback_rank, fallback_rank
    if "-" in text:
        parts = text.split("-", 1)
        try:
            lo = int(parts[0].strip())
            hi = int(parts[1].strip())
            return text, min(lo, hi), max(lo, hi)
        except ValueError:
            pass
    try:
        val = int(text)
        return text, val, val
    except ValueError:
        return text, fallback_rank, fallback_rank


def _infer_oi_max_score(
    contest_index: int,
    problem_index: int,
    standings_raw: list[dict[str, Any]],
) -> int:
    """Infer max problem score for OI contests (default 100, higher if observed)."""
    observed_max = 100
    for row in standings_raw:
        per_contests = row.get("per_contests") or []
        if contest_index >= len(per_contests):
            continue
        pc = per_contests[contest_index] or {}
        for arr_key in ("tasks", "upsolving"):
            arr = pc.get(arr_key)
            if isinstance(arr, list) and problem_index < len(arr):
                val = arr[problem_index]
                if isinstance(val, (int, float)) and val > observed_max:
                    observed_max = int(val)
    return observed_max


def _parse_acm_task(task_id: str, raw_c: int, raw_u: int) -> ParsedTaskResult:
    solved_c = raw_c > 0
    solved_u = (not solved_c) and (raw_u > 0)
    is_solved = solved_c or solved_u
    if solved_c:
        status = "solved"
        attempts = raw_c
    elif solved_u:
        status = "upsolved"
        attempts = raw_u
    elif raw_c < 0 or raw_u < 0:
        status = "attempted"
        attempts = max(abs(raw_c) if raw_c < 0 else 0, abs(raw_u) if raw_u < 0 else 0)
    else:
        status = "unattempted"
        attempts = 0

    return ParsedTaskResult(
        task_id=task_id,
        has_data=True,
        is_solved=is_solved,
        solved_in_contest=solved_c,
        solved_upsolving=solved_u,
        status=status,
        official_score=1 if solved_c else 0,
        best_score=1 if is_solved else 0,
        max_score=1,
        attempts=attempts,
        raw_contest=raw_c,
        raw_upsolving=raw_u,
    )


def _parse_oi_task(task_id: str, raw_c: int, raw_u: int, max_score: int) -> ParsedTaskResult:
    c_score = raw_c if raw_c >= 0 else 0
    u_score = raw_u if raw_u >= 0 else 0
    best_score = max(c_score, u_score)

    solved_c = c_score >= max_score
    solved_u = (not solved_c) and (best_score >= max_score)
    is_solved = best_score >= max_score

    if raw_c == -1 and raw_u == -1:
        status = "unattempted"
    elif is_solved:
        status = "upsolved" if solved_u else "solved"
    elif best_score > 0:
        status = "partial"
    else:
        status = "attempted"

    return ParsedTaskResult(
        task_id=task_id,
        has_data=True,
        is_solved=is_solved,
        solved_in_contest=solved_c,
        solved_upsolving=solved_u,
        status=status,
        official_score=c_score,
        best_score=best_score,
        max_score=max_score,
        attempts=0,
        raw_contest=raw_c,
        raw_upsolving=raw_u,
    )


def parse_standings(
    course_id: str,
    payload: dict[str, Any],
    course_meta: dict[str, dict[str, str]] | None = None,
) -> ParsedStandings:
    """Parse raw AlgoCourses standings JSON into normalized dataclasses."""
    meta_map = course_meta or {}
    contests_raw = payload.get("contests") or []
    standings_raw = payload.get("standings") or []
    filters_raw = payload.get("filters") or []
    selected_filter = str(payload.get("selected_filter") or course_id)

    filters = [
        {"tag": str(f.get("tag", "")), "name": str(f.get("name", ""))}
        for f in filters_raw
        if isinstance(f, dict) and f.get("tag")
    ]

    contests: list[dict[str, Any]] = []
    problems: list[ParsedProblem] = []
    contest_problems: list[list[ParsedProblem]] = []
    global_idx = 1

    for c_idx, c_raw in enumerate(contests_raw):
        cid = int(c_raw.get("contest_id") or c_idx + 1)
        cname = str(c_raw.get("name") or f"Контест {cid}").strip()
        is_acm = bool(c_raw.get("is_acm", True))
        c_meta = meta_map.get(str(cid), {})
        lesson_date = c_meta.get("lesson_date", "")
        deadline = c_meta.get("deadline", "")

        prob_defs = c_raw.get("problems") or []
        c_probs: list[ParsedProblem] = []
        for p_idx, p_raw in enumerate(prob_defs):
            short = str(p_raw.get("short") or chr(ord("A") + p_idx)).strip()
            long_name = str(p_raw.get("long") or short).strip()
            max_score = 1 if is_acm else _infer_oi_max_score(c_idx, p_idx, standings_raw)
            task_id = f"{cid}:{short}"
            prob = ParsedProblem(
                task_id=task_id,
                global_index=global_idx,
                contest_id=cid,
                contest_name=cname,
                contest_index=c_idx,
                problem_index=p_idx,
                short=short,
                long=long_name,
                is_acm=is_acm,
                max_score=max_score,
                lesson_date=lesson_date,
                deadline=deadline,
            )
            problems.append(prob)
            c_probs.append(prob)
            global_idx += 1

        contest_problems.append(c_probs)
        contests.append(
            {
                "contest_id": cid,
                "name": cname,
                "is_acm": is_acm,
                "task_number": len(c_probs),
                "lesson_date": lesson_date,
                "deadline": deadline,
            }
        )

    students: list[ParsedStudent] = []
    for row_idx, row in enumerate(standings_raw):
        name = str(row.get("name") or "").strip()
        if not name:
            continue
        place_str, rank_min, rank_max = parse_place_range(row.get("place"), row_idx + 1)
        official_score = int(row.get("score") or 0)
        per_contests = row.get("per_contests") or []

        tasks_map: dict[str, ParsedTaskResult] = {}
        contest_scores: list[dict[str, Any]] = []
        total_solved = 0
        in_contest_solved = 0
        upsolving_solved = 0

        for c_idx, c_probs in enumerate(contest_problems):
            pc = per_contests[c_idx] if c_idx < len(per_contests) and isinstance(per_contests[c_idx], dict) else {}
            raw_tasks = pc.get("tasks")
            raw_upsolving = pc.get("upsolving")
            pc_score = int(pc.get("score") or 0)
            c_info = contests[c_idx]
            is_acm = c_info["is_acm"]

            contest_scores.append(
                {
                    "contest_id": c_info["contest_id"],
                    "name": c_info["name"],
                    "score": pc_score,
                    "has_data": raw_tasks is not None,
                }
            )

            if raw_tasks is None:
                for prob in c_probs:
                    tasks_map[prob.task_id] = ParsedTaskResult(
                        task_id=prob.task_id,
                        has_data=False,
                        is_solved=False,
                        solved_in_contest=False,
                        solved_upsolving=False,
                        status="no_data",
                        official_score=0,
                        best_score=0,
                        max_score=prob.max_score,
                        attempts=0,
                        raw_contest=None,
                        raw_upsolving=None,
                    )
                continue

            for p_idx, prob in enumerate(c_probs):
                raw_c = int(raw_tasks[p_idx]) if p_idx < len(raw_tasks) else 0
                raw_u = (
                    int(raw_upsolving[p_idx])
                    if isinstance(raw_upsolving, list) and p_idx < len(raw_upsolving)
                    else raw_c
                )
                res = (
                    _parse_acm_task(prob.task_id, raw_c, raw_u)
                    if is_acm
                    else _parse_oi_task(prob.task_id, raw_c, raw_u, prob.max_score)
                )
                tasks_map[prob.task_id] = res
                if res.is_solved:
                    total_solved += 1
                if res.solved_in_contest:
                    in_contest_solved += 1
                if res.solved_upsolving:
                    upsolving_solved += 1

        students.append(
            ParsedStudent(
                name=name,
                place=place_str,
                rank_min=rank_min,
                rank_max=rank_max,
                official_score=official_score,
                total_solved=total_solved,
                in_contest_solved=in_contest_solved,
                upsolving_solved=upsolving_solved,
                tasks=tasks_map,
                contest_scores=contest_scores,
            )
        )

    return ParsedStandings(
        course_id=course_id,
        selected_filter=selected_filter,
        filters=filters,
        contests=contests,
        problems=problems,
        students=students,
    )
