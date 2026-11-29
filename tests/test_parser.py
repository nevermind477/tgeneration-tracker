import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src" / "backend"))

from parser import parse_place_range, parse_standings  # noqa: E402
from student import find_student_matches, get_student_exact  # noqa: E402


SAMPLE_ACM_PAYLOAD = {
    "selected_filter": "c2026",
    "filters": [{"tag": "c2026", "name": "Все"}],
    "contests": [
        {
            "contest_id": 25001,
            "name": "Контейнеры",
            "is_acm": True,
            "problems": [
                {"short": "A", "long": "Задача A"},
                {"short": "B", "long": "Задача B"},
                {"short": "C", "long": "Задача C"},
            ],
        },
        {
            "contest_id": 25002,
            "name": "Линейные алгоритмы",
            "is_acm": True,
            "problems": [
                {"short": "A", "long": "RSQ"},
                {"short": "B", "long": "Два указателя"},
            ],
        },
    ],
    "standings": [
        {
            "place": "1",
            "name": "Иванов Иван",
            "score": 4,
            "per_contests": [
                {"score": 2, "tasks": [1, 3, -2], "upsolving": [1, 3, 4]},
                {"score": 2, "tasks": [1, 2], "upsolving": [1, 2]},
            ],
        },
        {
            "place": "2-3",
            "name": "Петрова Анна",
            "score": 2,
            "per_contests": [
                {"score": 2, "tasks": [1, 1, 0], "upsolving": [1, 1, 0]},
                {"score": 0, "tasks": None, "upsolving": None},
            ],
        },
        {
            "place": "2-3",
            "name": "Сидоров Пётр",
            "score": 2,
            "per_contests": [
                {"score": 1, "tasks": [2, -1, 0], "upsolving": [2, 3, 0]},
                {"score": 1, "tasks": [1, 0], "upsolving": [1, 0]},
            ],
        },
    ],
}


SAMPLE_OI_PAYLOAD = {
    "selected_filter": "munic2026",
    "filters": [],
    "contests": [
        {
            "contest_id": 30001,
            "name": "Тур 1",
            "is_acm": False,
            "problems": [
                {"short": "A", "long": "Сумма"},
                {"short": "B", "long": "Граф"},
            ],
        }
    ],
    "standings": [
        {
            "place": "1",
            "name": "Смирнов Алексей",
            "score": 150,
            "per_contests": [
                {"score": 150, "tasks": [100, 50], "upsolving": [100, 100]},
            ],
        },
        {
            "place": "2",
            "name": "Кузнецов Олег",
            "score": 0,
            "per_contests": [
                {"score": 0, "tasks": [-1, 0], "upsolving": [-1, 0]},
            ],
        },
    ],
}


class ParserTests(unittest.TestCase):
    def test_parse_place_range(self):
        self.assertEqual(parse_place_range("1", 9), ("1", 1, 1))
        self.assertEqual(parse_place_range("3-5", 9), ("3-5", 3, 5))
        self.assertEqual(parse_place_range("", 7), ("7", 7, 7))

    def test_acm_parsing_and_missing_contest_data(self):
        parsed = parse_standings("c2026", SAMPLE_ACM_PAYLOAD)
        self.assertEqual(len(parsed.problems), 5)
        self.assertEqual(len(parsed.students), 3)

        ivan = parsed.students[0]
        self.assertEqual(ivan.official_score, 4)
        self.assertEqual(ivan.in_contest_solved, 4)
        self.assertEqual(ivan.upsolving_solved, 1)
        self.assertEqual(ivan.total_solved, 5)
        self.assertEqual(ivan.tasks["25001:C"].status, "upsolved")

        anna = parsed.students[1]
        self.assertEqual(anna.rank_min, 2)
        self.assertEqual(anna.rank_max, 3)
        self.assertFalse(anna.tasks["25002:A"].has_data)
        self.assertEqual(anna.tasks["25002:A"].status, "no_data")

    def test_oi_parsing(self):
        parsed = parse_standings("munic2026", SAMPLE_OI_PAYLOAD)
        alex = parsed.students[0]
        self.assertEqual(alex.tasks["30001:A"].status, "solved")
        self.assertEqual(alex.tasks["30001:B"].status, "upsolved")
        self.assertEqual(alex.tasks["30001:B"].official_score, 50)
        self.assertEqual(alex.tasks["30001:B"].best_score, 100)

        oleg = parsed.students[1]
        self.assertEqual(oleg.tasks["30001:A"].status, "unattempted")
        self.assertEqual(oleg.tasks["30001:B"].status, "attempted")

    def test_student_matcher_handles_swapped_order_and_yo(self):
        parsed = parse_standings("c2026", SAMPLE_ACM_PAYLOAD)
        matches = find_student_matches("Петр Сидоров", parsed.students)
        self.assertEqual(len(matches), 1)
        self.assertEqual(matches[0].name, "Сидоров Пётр")
        self.assertEqual(matches[0].match_kind, "tokens_exact")
        self.assertIsNotNone(get_student_exact("петр сидоров", parsed.students))


if __name__ == "__main__":
    unittest.main()
