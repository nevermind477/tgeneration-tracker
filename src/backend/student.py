"""Student matching logic for AlgoCourses standings."""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Iterable

from parser import ParsedStudent


def normalize_name(value: str) -> str:
    """Normalize student full name for matching (casefold, whitespace, ё -> е)."""
    cleaned = re.sub(r"\s+", " ", str(value or "").strip()).casefold()
    return cleaned.replace("ё", "е")


def _tokenize(value: str) -> list[str]:
    norm = normalize_name(value)
    return [tok for tok in re.split(r"[\s,.-]+", norm) if tok]


@dataclass(frozen=True)
class MatchCandidate:
    """Ranked student match candidate."""

    name: str
    place: str
    score: int
    total_solved: int
    match_kind: str  # "exact" | "tokens_exact" | "prefix" | "substring" | "tokens_partial"
    confidence: int  # higher is better

    def to_dict(self) -> dict[str, object]:
        return {
            "name": self.name,
            "place": self.place,
            "score": self.score,
            "total_solved": self.total_solved,
            "match_kind": self.match_kind,
            "confidence": self.confidence,
        }


def find_student_matches(
    query: str,
    students: Iterable[ParsedStudent],
    limit: int = 20,
) -> list[MatchCandidate]:
    """Find and rank students matching the user's entered name."""
    norm_q = normalize_name(query)
    if not norm_q:
        return []
    q_tokens = _tokenize(query)
    q_token_set = set(q_tokens)

    matches: list[MatchCandidate] = []
    for student in students:
        norm_s = normalize_name(student.name)
        s_tokens = _tokenize(student.name)
        s_token_set = set(s_tokens)

        if norm_s == norm_q:
            kind, conf = "exact", 100
        elif q_token_set and s_token_set == q_token_set:
            # Handles "Вилков Тимофей" vs "Тимофей Вилков"
            kind, conf = "tokens_exact", 95
        elif norm_s.startswith(norm_q):
            kind, conf = "prefix", 85
        elif norm_q in norm_s:
            kind, conf = "substring", 75
        elif q_token_set and all(
            any(st.startswith(qt) or qt in st for st in s_tokens) for qt in q_tokens
        ):
            kind, conf = "tokens_partial", 65
        else:
            continue

        matches.append(
            MatchCandidate(
                name=student.name,
                place=student.place,
                score=student.official_score,
                total_solved=student.total_solved,
                match_kind=kind,
                confidence=conf,
            )
        )

    matches.sort(key=lambda m: (-m.confidence, -m.score, m.name))
    return matches[:limit]


def get_student_exact(name: str, students: Iterable[ParsedStudent]) -> ParsedStudent | None:
    """Return exact (normalized) student entry if present."""
    norm_target = normalize_name(name)
    if not norm_target:
        return None
    for student in students:
        if normalize_name(student.name) == norm_target:
            return student
    # Fallback: unique token-set match
    target_tokens = set(_tokenize(name))
    token_hits = [s for s in students if target_tokens and set(_tokenize(s.name)) == target_tokens]
    if len(token_hits) == 1:
        return token_hits[0]
    return None
