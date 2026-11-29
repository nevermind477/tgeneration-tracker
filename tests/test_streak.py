import sys
import unittest
from datetime import date
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src" / "backend"))

from streak import compute_win_streak  # noqa: E402


def _task(task_id: str, solved_date: str | None, is_baseline: int = 0) -> dict:
    return {
        "task_id": task_id,
        "contest_id": 1,
        "contest_name": "C1",
        "task_short": task_id,
        "task_name": f"Task {task_id}",
        "score": 1,
        "status": "solved",
        "solved_date": solved_date,
        "is_baseline": is_baseline,
    }


class StreakTests(unittest.TestCase):
    def test_baseline_tasks_do_not_invent_streak(self):
        res = compute_win_streak(
            [_task("A", None, is_baseline=1), _task("B", "2026-11-29", is_baseline=1)],
            [],
            "2026-11-29",
            today=date(2026, 11, 29),
        )
        self.assertEqual(res["current_streak"], 0)
        self.assertEqual(res["max_streak"], 0)
        self.assertEqual(res["active_days"], 0)

    def test_consecutive_days_and_broken_streak(self):
        tasks = [
            _task("A", "2026-11-20"),
            _task("B", "2026-11-21"),
            _task("C", "2026-11-22"),
            # gap on Nov 23-26
            _task("D", "2026-11-27"),
            _task("E", "2026-11-28"),
            _task("F", "2026-11-29"),
            _task("G", "2026-11-29"),  # same day, shouldn't make streak 4
        ]
        res = compute_win_streak(tasks, [], "2026-11-20", today=date(2026, 11, 29))
        self.assertEqual(res["current_streak"], 3)
        self.assertEqual(res["max_streak"], 3)
        self.assertEqual(res["active_days"], 6)
        self.assertEqual(res["avg_streak"], 3.0)
        self.assertTrue(res["solved_today"])
        self.assertFalse(res["at_risk"])

    def test_yesterday_active_today_pending_shows_at_risk(self):
        tasks = [_task("A", "2026-11-27"), _task("B", "2026-11-28")]
        res = compute_win_streak(tasks, [], "2026-11-27", today=date(2026, 11, 29))
        self.assertEqual(res["current_streak"], 2)
        self.assertFalse(res["solved_today"])
        self.assertTrue(res["at_risk"])

    def test_two_days_gap_resets_current_streak(self):
        tasks = [_task("A", "2026-11-25"), _task("B", "2026-11-26")]
        res = compute_win_streak(tasks, [], "2026-11-25", today=date(2026, 11, 29))
        self.assertEqual(res["current_streak"], 0)
        self.assertEqual(res["max_streak"], 2)


if __name__ == "__main__":
    unittest.main()
