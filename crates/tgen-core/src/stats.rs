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
}

pub fn student_summary(payload: &StandingsPayload, student_name: &str) -> Option<StudentSummary> {
    let student = payload.find_student(student_name)?;
    let (rank_min, rank_max) = place_bounds(&student.place)
        .map(|(min, max)| (Some(min), Some(max)))
        .unwrap_or((None, None));
    Some(StudentSummary {
        name: student.name.clone(),
        place: student.place.clone(),
        rank_min,
        rank_max,
        score: student.score,
        total_participants: payload.standings.len(),
    })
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
}
