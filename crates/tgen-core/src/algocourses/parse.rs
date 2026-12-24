use std::collections::BTreeMap;

use chrono::{DateTime, FixedOffset, NaiveDateTime, TimeZone, Utc};
use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

const MOSCOW_OFFSET_SECONDS: i32 = 3 * 60 * 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Deadline {
    pub contest_id: String,
    pub title: String,
    pub lesson_date: Option<String>,
    pub due_raw: String,
    pub due_at: Option<DateTime<Utc>>,
}

/// Parse lesson blocks from `/courses/{course_id}`.
///
/// The site wraps each lesson in `.course-badge` with `.lesson_date`,
/// `.lesson_topic`, a `/standings/<id>` link and a `.contest_name` that may
/// contain `Дедлайн: DD.MM.YYYY HH:MM`.
pub fn parse_deadlines(html: &str, course_id: &str) -> Result<Vec<Deadline>> {
    let document = Html::parse_document(html);
    let block_selector = selector(".course-badge")?;
    let date_selector = selector(".lesson_date")?;
    let topic_selector = selector(".lesson_topic")?;
    let link_selector = selector("a[href*=\"/standings/\"]")?;
    let name_selector = selector(".contest_name")?;

    let mut by_contest: BTreeMap<String, Deadline> = BTreeMap::new();

    for block in document.select(&block_selector) {
        let lesson_date = first_text(block, &date_selector);
        let title = first_text(block, &topic_selector).unwrap_or_default();

        let contest_id = block
            .select(&link_selector)
            .filter_map(|link| link.value().attr("href"))
            .filter_map(contest_id_from_href)
            .next();

        let Some(contest_id) = contest_id else {
            continue;
        };

        let due_raw = block
            .select(&name_selector)
            .map(text_of)
            .find_map(|text| {
                let text = collapse_whitespace(&text);
                text.contains("Дедлайн").then_some(text)
            })
            .unwrap_or_default();

        let due_at = parse_due(&due_raw);

        let deadline = Deadline {
            contest_id: contest_id.clone(),
            title: title.clone(),
            lesson_date: lesson_date.clone(),
            due_raw,
            due_at,
        };

        // Keep the most specific (non-empty deadline) entry for a contest.
        by_contest
            .entry(contest_id)
            .and_modify(|existing| {
                if existing.due_at.is_none() && deadline.due_at.is_some() {
                    *existing = deadline.clone();
                }
            })
            .or_insert(deadline);
    }

    if by_contest.is_empty() {
        tracing::debug!(course_id, "no lesson blocks found on course page");
    }

    Ok(by_contest.into_values().collect())
}

pub fn parse_due(raw: &str) -> Option<DateTime<Utc>> {
    let value = raw
        .split_once("Дедлайн:")
        .map(|(_, rest)| rest)
        .unwrap_or(raw)
        .trim();

    let naive = NaiveDateTime::parse_from_str(value, "%d.%m.%Y %H:%M").ok()?;
    let offset = FixedOffset::east_opt(MOSCOW_OFFSET_SECONDS)?;
    offset
        .from_local_datetime(&naive)
        .single()
        .map(|value| value.with_timezone(&Utc))
}

fn contest_id_from_href(href: &str) -> Option<String> {
    let trimmed = href.trim_end_matches('/');
    let id = trimmed.rsplit('/').next()?;
    (!id.is_empty() && id.chars().all(|ch| ch.is_ascii_digit())).then(|| id.to_string())
}

fn first_text(element: ElementRef<'_>, selector: &Selector) -> Option<String> {
    element
        .select(selector)
        .next()
        .map(text_of)
        .map(|text| collapse_whitespace(&text))
        .filter(|text| !text.is_empty())
}

fn text_of(element: ElementRef<'_>) -> String {
    element.text().collect::<Vec<_>>().join(" ")
}

fn collapse_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn selector(value: &str) -> Result<Selector> {
    Selector::parse(value).map_err(|err| Error::Parse(format!("invalid selector {value}: {err:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &str = r#"
        <div class="course course-badge">
          <div class="lesson_date"> 28 ноября 2026 г.</div>
          <div class="lesson_topic"> Линейные алгоритмы 2</div>
          <a class="contest_link" href="/courses/c2026/standings/25009">Результаты</a>
          <div class="contest_name">Контест</div>
          <div class="contest_name">Дедлайн: 19.12.2026 16:00</div>
        </div>
        <div class="course course-badge">
          <div class="lesson_date"> 5 декабря 2026 г.</div>
          <div class="lesson_topic"> Графы 1</div>
          <a class="contest_link" href="/courses/c2026/standings/25010/">Результаты</a>
          <div class="contest_name">Дедлайн: 05.12.2026 16:00</div>
        </div>
    "#;

    #[test]
    fn parses_deadlines() {
        let deadlines = parse_deadlines(HTML, "c2026").expect("parse");
        assert_eq!(deadlines.len(), 2);
        assert_eq!(deadlines[0].contest_id, "25009");
        assert_eq!(deadlines[0].title, "Линейные алгоритмы 2");
        assert_eq!(
            deadlines[0].due_at.expect("due").to_rfc3339(),
            "2026-12-19T13:00:00+00:00"
        );
        assert_eq!(deadlines[1].contest_id, "25010");
    }

    #[test]
    fn parses_due_with_moscow_offset() {
        let due = parse_due("Дедлайн: 19.12.2026 16:00").expect("due");
        assert_eq!(due.to_rfc3339(), "2026-12-19T13:00:00+00:00");
    }
    #[test]
    fn ignores_non_numeric_standings_links() {
        let html = r#"
            <div class="course course-badge">
              <div class="lesson_date"> 1 января 2027 г.</div>
              <div class="lesson_topic"> Зачёт</div>
              <a href="/courses/c2026/standings/">Общая таблица</a>
            </div>
        "#;
        let deadlines = parse_deadlines(html, "c2026").expect("parse");
        assert!(deadlines.is_empty());
    }
}
