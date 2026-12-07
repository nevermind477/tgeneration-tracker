use reqwest::Client;
use url::Url;

use crate::error::{Error, Result};
use crate::http;
use crate::models::StandingsPayload;

use super::{BASE_URL, Deadline, parse_deadlines};

#[derive(Debug, Clone)]
pub struct AlgoCoursesClient {
    http: Client,
    base: Url,
}

impl AlgoCoursesClient {
    pub fn new() -> Result<Self> {
        let base = std::env::var("TGEN_ALGOCOURSES_BASE").unwrap_or_else(|_| BASE_URL.to_string());
        Self::with_base(&base)
    }

    pub fn with_base(base: &str) -> Result<Self> {
        let mut base = Url::parse(base)?;
        if !base.path().ends_with('/') {
            let path = format!("{}/", base.path());
            base.set_path(&path);
        }
        Ok(Self {
            http: http::client()?,
            base,
        })
    }

    pub async fn standings(&self, course: &str, filter: &str) -> Result<StandingsPayload> {
        let url = self.url(&["api", "standings", course, filter])?;
        http::get_json(&self.http, url).await
    }

    pub async fn course_html(&self, course: &str) -> Result<String> {
        let url = self.url(&["courses", course])?;
        http::get_text(&self.http, url).await
    }

    pub async fn deadlines(&self, course: &str) -> Result<Vec<Deadline>> {
        let html = self.course_html(course).await?;
        parse_deadlines(&html, course)
    }

    fn url(&self, segments: &[&str]) -> Result<Url> {
        let mut url = self.base.clone();
        {
            let mut path = url
                .path_segments_mut()
                .map_err(|_| Error::Parse("base url cannot have path segments".into()))?;
            path.clear();
            for segment in segments {
                path.push(segment);
            }
        }
        Ok(url)
    }
}
