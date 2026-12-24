use serde::{Deserialize, Serialize};

use crate::models::StandingsPayload;

/// Parse `167-169`, `3`, `—`, empty into optional bounds.
pub fn place_bounds(place: &str) -> Option<(i64, i64)> {
    let value = place.trim();
    if value.is_empty() || value == "—" || value == "-" {
        return None;
    }
    if let Some((left, right)) = value.split_once('-') {
        let min = left.trim().parse::<i64>().ok()?;
        let max = right.trim().parse::<i64>().ok()?;
        return (min <= max).then_some((min, max));
    }
    let place = value.parse::<i64>().ok()?;
    Some((place, place))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudentSummary {
    pub name: String,
    pub place: String,
    pub rank_min: Option<i64>,
    pub rank_max: Option<i64>,
    pub score: i64,
    pub total_participants: usize,
    #[serde(default)]
    pub total_solved: i64,
    #[serde(default)]
    pub in_contest_solved: i64,
    #[serde(default)]
    pub upsolving_solved: i64,
    #[serde(default)]
    pub total_problems: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProblemProgress {
    pub short: String,
    pub long: String,
    pub score: i64,
    pub solved: bool,
    pub in_contest: bool,
    pub upsolved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContestProgress {
    pub contest_id: i64,
    pub task_number: i64,
    pub name: String,
    pub is_acm: bool,
    pub solved: usize,
    pub total: usize,
    pub problems: Vec<ProblemProgress>,
}

/// Per-problem and per-contest solved progress from a standings payload.
///
/// A problem counts as solved when either the in-contest score or the
/// upsolving score is positive. In-contest takes precedence for status.
pub fn contests_progress(payload: &StandingsPayload, student_name: &str) -> Vec<ContestProgress> {
    let student = payload.find_student(student_name);
    let mut contests = Vec::with_capacity(payload.contests.len());
    for (contest_index, contest) in payload.contests.iter().enumerate() {
        let per_contest = student.and_then(|value| value.per_contests.get(contest_index));
        let mut solved_count = 0usize;
        let problems = contest
            .problems
            .iter()
            .enumerate()
            .map(|(problem_index, problem)| {
                let task_score = per_contest
                    .and_then(|value| value.tasks.get(problem_index))
                    .copied()
                    .unwrap_or(0);
                let upsolving_score = per_contest
                    .and_then(|value| value.upsolving.get(problem_index))
                    .copied()
                    .unwrap_or(0);
                let score = task_score.max(upsolving_score);
                let in_contest = task_score > 0;
                let upsolved = !in_contest && upsolving_score > 0;
                let solved = in_contest || upsolved;
                if solved {
                    solved_count += 1;
                }
                ProblemProgress {
                    short: problem.short.clone(),
                    long: problem.long.clone(),
                    score,
                    solved,
                    in_contest,
                    upsolved,
                }
            })
            .collect::<Vec<_>>();
        contests.push(ContestProgress {
            contest_id: contest.contest_id,
            task_number: contest.task_number,
            name: contest.name.clone(),
            is_acm: contest.is_acm,
            solved: solved_count,
            total: problems.len(),
            problems,
        });
    }
    contests
}

pub fn student_summary(payload: &StandingsPayload, student_name: &str) -> Option<StudentSummary> {
    let student = payload.find_student(student_name)?;
    let (rank_min, rank_max) = place_bounds(&student.place)
        .map(|(min, max)| (Some(min), Some(max)))
        .unwrap_or((None, None));
    let progress = contests_progress(payload, student_name);
    let total_solved = progress.iter().map(|item| item.solved as i64).sum();
    let in_contest_solved = progress
        .iter()
        .flat_map(|item| item.problems.iter())
        .filter(|problem| problem.in_contest)
        .count() as i64;
    let total_problems = progress.iter().map(|item| item.total).sum();
    Some(StudentSummary {
        name: student.name.clone(),
        place: student.place.clone(),
        rank_min,
        rank_max,
        score: student.score,
        total_participants: payload.standings.len(),
        total_solved,
        in_contest_solved,
        upsolving_solved: total_solved - in_contest_solved,
        total_problems,
    })
}

/// Stable synthetic problem id for standings/v1 tasks.
///
/// This is the same FNV-based key used by the v1 import and standings
/// observations, so rows can be joined back to contest problems.
pub fn standings_prob_id(contest_id: i64, short: &str) -> i64 {
    let mut hash = 14_695_981_039_346_656_037u64;
    for byte in format!("{contest_id}:{contest_id}:{short}").bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    (hash & 0x7fff_ffff_ffff_ffff) as i64 % 1_000_000_000
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProblemLabel {
    pub contest_name: String,
    pub short: String,
    pub long: String,
    pub in_contest: bool,
    pub upsolved: bool,
}

/// Map a stored synthetic prob_id back to the current contest problem.
pub fn problem_label(
    payload: &StandingsPayload,
    student_name: &str,
    contest_id: i64,
    prob_id: i64,
) -> ProblemLabel {
    let Some(contest_index) = payload
        .contests
        .iter()
        .position(|contest| contest.contest_id == contest_id)
    else {
        return ProblemLabel {
            contest_name: String::new(),
            short: prob_id.to_string(),
            long: String::new(),
            in_contest: false,
            upsolved: false,
        };
    };
    let contest = &payload.contests[contest_index];
    let student = payload.find_student(student_name);
    let per_contest = student.and_then(|value| value.per_contests.get(contest_index));
    for (problem_index, problem) in contest.problems.iter().enumerate() {
        if standings_prob_id(contest_id, &problem.short) != prob_id {
            continue;
        }
        let task_score = per_contest
            .and_then(|value| value.tasks.get(problem_index))
            .copied()
            .unwrap_or(0);
        let upsolving_score = per_contest
            .and_then(|value| value.upsolving.get(problem_index))
            .copied()
            .unwrap_or(0);
        let in_contest = task_score > 0;
        return ProblemLabel {
            contest_name: contest.name.clone(),
            short: problem.short.clone(),
            long: problem.long.clone(),
            in_contest,
            upsolved: !in_contest && upsolving_score > 0,
        };
    }
    ProblemLabel {
        contest_name: contest.name.clone(),
        short: prob_id.to_string(),
        long: String::new(),
        in_contest: false,
        upsolved: false,
    }
}

pub fn top_students(
    payload: &StandingsPayload,
    limit: usize,
) -> Vec<&crate::models::StudentStanding> {
    let mut students: Vec<_> = payload.standings.iter().collect();
    students.sort_by_key(|student| {
        place_bounds(&student.place)
            .map(|(min, _)| min)
            .unwrap_or(i64::MAX)
    });
    students.truncate(limit);
    students
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_place_ranges() {
        assert_eq!(place_bounds("167-169"), Some((167, 169)));
        assert_eq!(place_bounds("3"), Some((3, 3)));
        assert_eq!(place_bounds("—"), None);
        assert_eq!(place_bounds(""), None);
    }

    #[test]
    fn summarizes_student() {
        let payload: StandingsPayload = serde_json::from_str(
            r#"{"standings":[
                {"name":"A","place":"2","score":10},
                {"name":"B","place":"1","score":20}
            ]}"#,
        )
        .expect("payload");
        let summary = student_summary(&payload, "a").expect("student");
        assert_eq!(summary.rank_min, Some(2));
        assert_eq!(summary.total_participants, 2);
        assert_eq!(top_students(&payload, 1)[0].name, "B");
    }

    #[test]
    fn counts_in_contest_and_upsolving_solves() {
        let payload: StandingsPayload = serde_json::from_str(
            r#"{
              "contests": [
                {"contest_id": 1, "name": "C1", "problems": [
                  {"short": "A", "long": "A"}, {"short": "B", "long": "B"}
                ]},
                {"contest_id": 2, "name": "C2", "problems": [
                  {"short": "A", "long": "A"}, {"short": "B", "long": "B"}
                ]}
              ],
              "standings": [{
                "name": "Иван", "place": "1", "score": 3,
                "per_contests": [
                  {"tasks": [1, 0], "upsolving": [1, 2], "score": 3},
                  {"tasks": [0, 0], "upsolving": [0, 5], "score": 0}
                ]
              }]
            }"#,
        )
        .expect("payload");
        let summary = student_summary(&payload, "Иван").expect("student");
        assert_eq!(summary.total_solved, 3);
        assert_eq!(summary.in_contest_solved, 1);
        assert_eq!(summary.upsolving_solved, 2);
        assert_eq!(summary.total_problems, 4);
        let progress = contests_progress(&payload, "Иван");
        assert_eq!(progress[0].solved, 2);
        assert_eq!(progress[1].solved, 1);
        assert!(progress[0].problems[1].upsolved);
        assert!(!progress[0].problems[1].in_contest);
        let first = problem_label(&payload, "Иван", 1, standings_prob_id(1, "A"));
        assert!(first.in_contest);
        let second = problem_label(&payload, "Иван", 1, standings_prob_id(1, "B"));
        assert!(second.upsolved);
    }
}
