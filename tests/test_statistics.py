import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src" / "backend"))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from parser import parse_standings  # noqa: E402
from statistics import (  # noqa: E402
    build_leaderboard,
    build_personal_rating,
    build_progress_dynamics,
    build_task_analytics,
)
from test_parser import SAMPLE_ACM_PAYLOAD  # noqa: E402


class StatisticsTests(unittest.TestCase):
    def setUp(self):
        self.parsed = parse_standings("c2026", SAMPLE_ACM_PAYLOAD)

    def test_personal_rating_with_ties(self):
        anna = self.parsed.students[1]
        rating = build_personal_rating(self.parsed, anna)
        self.assertEqual(rating["place"], "2-3")
        self.assertEqual(rating["total_participants"], 3)
        self.assertEqual(rating["participants_above"], 1)
        self.assertEqual(rating["participants_tied"], 1)
        self.assertEqual(rating["participants_below"], 0)
        self.assertEqual(rating["gap_to_above"], 2)
        self.assertEqual(rating["above_name"], "Иванов Иван")
        self.assertIsNone(rating["lead_over_below"])

    def test_task_analytics_denominators_and_sorting(self):
        ivan = self.parsed.students[0]
        tasks = build_task_analytics(self.parsed, ivan, sort_by="number")
        by_id = {t["task_id"]: t for t in tasks}

        # 25001:A solved by all 3 out of 3 with data -> 100%
        self.assertEqual(by_id["25001:A"]["solved_count"], 3)
        self.assertEqual(by_id["25001:A"]["participants_with_data"], 3)
        self.assertEqual(by_id["25001:A"]["solved_pct"], 100.0)
        self.assertEqual(by_id["25001:A"]["user_task_rank"], "1-3")

        # 25002:A only 2 participants have data (Anna has tasks=None)
        self.assertEqual(by_id["25002:A"]["participants_with_data"], 2)
        self.assertEqual(by_id["25002:A"]["solved_count"], 2)
        self.assertEqual(by_id["25002:A"]["solved_pct"], 100.0)
        self.assertAlmostEqual(by_id["25002:A"]["solved_pct_table"], 66.7, places=1)

        # Difficulty sort puts hardest (lowest solve_pct) first
        hard_first = build_task_analytics(self.parsed, ivan, sort_by="difficulty")
        self.assertGreaterEqual(hard_first[0]["difficulty"], hard_first[-1]["difficulty"])

    def test_leaderboard_highlights_user(self):
        anna = self.parsed.students[1]
        lb = build_leaderboard(self.parsed, anna)
        self.assertEqual(len(lb["rows"]), 3)
        highlighted = [r["name"] for r in lb["rows"] if r["is_user"]]
        self.assertEqual(highlighted, ["Петрова Анна"])

    def test_progress_dynamics_insufficient_vs_multiple_days(self):
        one = build_progress_dynamics(
            [
                {
                    "captured_date": "2026-11-29",
                    "official_score": 10,
                    "rank_min": 5,
                    "place_str": "5",
                    "total_solved": 12,
                }
            ],
            {},
        )
        self.assertFalse(one["has_enough_history"])

        multi = build_progress_dynamics(
            [
                {
                    "captured_date": "2026-11-20",
                    "official_score": 10,
                    "rank_min": 8,
                    "place_str": "8",
                    "total_solved": 12,
                },
                {
                    "captured_date": "2026-11-29",
                    "official_score": 15,
                    "rank_min": 5,
                    "place_str": "5",
                    "total_solved": 18,
                },
            ],
            {"2026-11-29": 2},
        )
        self.assertTrue(multi["has_enough_history"])
        self.assertEqual(multi["score_delta"], 5)
        self.assertEqual(multi["rank_delta"], 3)
        self.assertEqual(multi["week_score_delta"], 5)


if __name__ == "__main__":
    unittest.main()
