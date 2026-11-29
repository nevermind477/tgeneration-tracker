import sys
import tempfile
import unittest
from datetime import date, datetime, timezone, timedelta
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src" / "backend"))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from activity import build_activity_heatmap, intensity_level  # noqa: E402
from database import TrackerDatabase  # noqa: E402
from parser import parse_standings  # noqa: E402
from test_parser import SAMPLE_ACM_PAYLOAD  # noqa: E402


class ActivityAndDatabaseTests(unittest.TestCase):
    def test_intensity_levels_and_custom_thresholds(self):
        default_t = [1, 2, 4, 6]
        self.assertEqual(intensity_level(0, default_t), 0)
        self.assertEqual(intensity_level(1, default_t), 1)
        self.assertEqual(intensity_level(2, default_t), 2)
        self.assertEqual(intensity_level(3, default_t), 2)
        self.assertEqual(intensity_level(4, default_t), 3)
        self.assertEqual(intensity_level(5, default_t), 3)
        self.assertEqual(intensity_level(6, default_t), 4)
        self.assertEqual(intensity_level(10, default_t), 4)

        custom_t = [1, 3, 5, 8]
        self.assertEqual(intensity_level(2, custom_t), 1)
        self.assertEqual(intensity_level(3, custom_t), 2)

    def test_heatmap_structure_and_stats(self):
        solved = [
            {
                "task_id": "1:A",
                "contest_id": 1,
                "contest_name": "C1",
                "task_short": "A",
                "task_name": "Alpha",
                "score": 1,
                "status": "solved",
                "solved_date": "2026-11-28",
                "is_baseline": 0,
            },
            {
                "task_id": "1:B",
                "contest_id": 1,
                "contest_name": "C1",
                "task_short": "B",
                "task_name": "Beta",
                "score": 1,
                "status": "solved",
                "solved_date": "2026-11-28",
                "is_baseline": 0,
            },
            {
                "task_id": "1:C",
                "contest_id": 1,
                "contest_name": "C1",
                "task_short": "C",
                "task_name": "Gamma",
                "score": 1,
                "status": "solved",
                "solved_date": "2026-11-29",
                "is_baseline": 0,
            },
            # Baseline should count in all_time if passed, NOT in daily tracked cells
            {
                "task_id": "0:A",
                "contest_id": 0,
                "contest_name": "C0",
                "task_short": "A",
                "task_name": "Base",
                "score": 1,
                "status": "solved",
                "solved_date": None,
                "is_baseline": 1,
            },
        ]
        hm = build_activity_heatmap(
            solved_tasks=solved,
            submission_events=[],
            history_start_date="2026-11-28",
            period="3m",
            thresholds=[1, 2, 4, 6],
            total_solved_all_time=4,
            today=date(2026, 11, 29),
        )
        self.assertEqual(hm["stats"]["total_solved_all_time"], 4)
        self.assertEqual(hm["stats"]["tracked_solved"], 3)
        self.assertEqual(hm["stats"]["active_days"], 2)
        self.assertEqual(hm["stats"]["max_tasks_per_day"], 2)
        self.assertEqual(hm["stats"]["most_productive_day"], "2026-11-28")
        self.assertEqual(len(hm["weeks"][0]["days"]), 7)

    def test_no_duplicate_counting_across_refreshes(self):
        with tempfile.TemporaryDirectory() as tmp:
            db = TrackerDatabase(Path(tmp) / "tracker.db")
            parsed1 = parse_standings("c2026", SAMPLE_ACM_PAYLOAD)
            s_key = "c2026:c2026:сидоров пётр"
            tz = timezone(timedelta(hours=3))

            # Day 1 baseline
            obs1 = db.record_student_observation(
                s_key, parsed1, parsed1.students[2], now_dt=datetime(2026, 11, 28, 12, 0, tzinfo=tz)
            )
            self.assertTrue(obs1["is_first_observation"])

            # Day 1 repeated refresh with identical data -> no new events
            obs2 = db.record_student_observation(
                s_key, parsed1, parsed1.students[2], now_dt=datetime(2026, 11, 28, 12, 15, tzinfo=tz)
            )
            self.assertFalse(obs2["is_first_observation"])
            self.assertEqual(obs2["newly_solved"], [])

            # Day 2: Sidorov solves 25001:C and 25002:B
            payload2 = {
                **SAMPLE_ACM_PAYLOAD,
                "standings": [
                    SAMPLE_ACM_PAYLOAD["standings"][0],
                    SAMPLE_ACM_PAYLOAD["standings"][1],
                    {
                        "place": "2",
                        "name": "Сидоров Пётр",
                        "score": 2,
                        "per_contests": [
                            {"score": 1, "tasks": [2, -1, 1], "upsolving": [2, 3, 1]},
                            {"score": 1, "tasks": [1, 1], "upsolving": [1, 1]},
                        ],
                    },
                ],
            }
            parsed2 = parse_standings("c2026", payload2)
            obs3 = db.record_student_observation(
                s_key, parsed2, parsed2.students[2], now_dt=datetime(2026, 11, 29, 10, 0, tzinfo=tz)
            )
            self.assertEqual(len(obs3["newly_solved"]), 2)

            # Another refresh same day -> still only 2 new tasks!
            obs4 = db.record_student_observation(
                s_key, parsed2, parsed2.students[2], now_dt=datetime(2026, 11, 29, 10, 15, tzinfo=tz)
            )
            self.assertEqual(obs4["newly_solved"], [])
            tracked = [t for t in db.get_tracked_solved_tasks(s_key) if not t["is_baseline"]]
            self.assertEqual(len(tracked), 2)


if __name__ == "__main__":
    unittest.main()
