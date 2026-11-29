#!/usr/bin/env python3
"""CLI JSON bridge between Quickshell QML UI and Python backend."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

BACKEND_DIR = Path(__file__).resolve().parent
if str(BACKEND_DIR) not in sys.path:
    sys.path.insert(0, str(BACKEND_DIR))

from database import TrackerDatabase, save_config  # noqa: E402
from updater import build_full_state, confirm_student, get_courses, search_students  # noqa: E402


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="T-Generation Tracker backend")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_courses = sub.add_parser("courses")
    p_courses.add_argument("--force", action="store_true")

    p_search = sub.add_parser("search")
    p_search.add_argument("--course", required=True)
    p_search.add_argument("--filter", default="")
    p_search.add_argument("--query", required=True)
    p_search.add_argument("--force", action="store_true")

    p_confirm = sub.add_parser("confirm")
    p_confirm.add_argument("--course", required=True)
    p_confirm.add_argument("--filter", default="")
    p_confirm.add_argument("--name", required=True)

    p_state = sub.add_parser("state")
    p_state.add_argument("--force", action="store_true")
    p_state.add_argument("--period", default=None, choices=["3m", "6m", "1y", "all"])
    p_state.add_argument("--sort", default="number", choices=["number", "difficulty", "solve_pct", "user_score"])
    p_state.add_argument("--desc", action="store_true")

    p_settings = sub.add_parser("settings")
    p_settings.add_argument("--set", dest="set_json", required=True)

    sub.add_parser("clear-cache")

    args = parser.parse_args(argv)
    db = TrackerDatabase()

    if args.cmd == "courses":
        out = {"ok": True, "courses": get_courses(db, force=args.force)}
    elif args.cmd == "search":
        out = search_students(db, args.course, args.filter or args.course, args.query, force=args.force)
    elif args.cmd == "confirm":
        out = confirm_student(args.course, args.filter or args.course, args.name, db=db)
    elif args.cmd == "state":
        out = build_full_state(
            db=db,
            force=args.force,
            period=args.period,
            sort_by=args.sort,
            sort_desc=args.desc,
        )
    elif args.cmd == "settings":
        updates = json.loads(args.set_json)
        if not isinstance(updates, dict):
            raise ValueError("--set must be a JSON object")
        new_cfg = save_config(updates)
        out = {"ok": True, "settings": new_cfg}
    elif args.cmd == "clear-cache":
        db.clear_cache()
        out = {"ok": True}
    else:
        out = {"ok": False, "error": f"Unknown command: {args.cmd}"}

    print(json.dumps(out, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
