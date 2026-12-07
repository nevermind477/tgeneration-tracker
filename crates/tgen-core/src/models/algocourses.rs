use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Response of `GET /api/standings/{course}/{filter}`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StandingsPayload {
    #[serde(default, deserialize_with = "deserialize_vec_or_default")]
    pub contests: Vec<Contest>,
    #[serde(default, deserialize_with = "deserialize_vec_or_default")]
    pub filters: Vec<Filter>,
    #[serde(default)]
    pub selected_filter: String,
    #[serde(default, deserialize_with = "deserialize_vec_or_default")]
    pub standings: Vec<StudentStanding>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Filter {
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub name: String,
}

impl StandingsPayload {
    pub fn find_student(&self, name: &str) -> Option<&StudentStanding> {
        let needle = normalize_name(name);
        if needle.is_empty() {
            return None;
        }
        self.standings
            .iter()
            .find(|student| normalize_name(&student.name) == needle)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Contest {
    #[serde(default)]
    pub contest_id: i64,
    #[serde(default)]
    pub task_number: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub is_acm: bool,
    #[serde(default, deserialize_with = "deserialize_vec_or_default")]
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Problem {
    #[serde(default)]
    pub short: String,
    #[serde(default)]
    pub long: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StudentStanding {
    #[serde(default)]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_place")]
    pub place: String,
    #[serde(default)]
    pub score: i64,
    #[serde(default, deserialize_with = "deserialize_vec_or_default")]
    pub per_contests: Vec<PerContest>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PerContest {
    #[serde(default, deserialize_with = "deserialize_vec_or_default")]
    pub tasks: Vec<i64>,
    #[serde(default, deserialize_with = "deserialize_vec_or_default")]
    pub upsolving: Vec<i64>,
    #[serde(default)]
    pub score: i64,
}

fn deserialize_place<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    Ok(match value {
        Value::String(text) => text,
        Value::Number(number) => number.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    })
}

fn deserialize_vec_or_default<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
}

pub fn normalize_name(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .replace('ё', "е")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_accepts_string_and_number() {
        let payload: StandingsPayload = serde_json::from_str(
            r#"{
                "standings": [
                    {"name": "A", "place": "167-169", "score": 52},
                    {"name": "B", "place": 3, "score": 10}
                ]
            }"#,
        )
        .expect("payload");
        assert_eq!(payload.standings[0].place, "167-169");
        assert_eq!(payload.standings[1].place, "3");
    }

    #[test]
    fn finds_student_case_insensitively() {
        let payload: StandingsPayload = serde_json::from_str(
            r#"{"standings":[{"name":"Тимофей Вилков","place":"1","score":1}]}"#,
        )
        .expect("payload");
        assert!(payload.find_student("тимофей вилков").is_some());
    }
}
