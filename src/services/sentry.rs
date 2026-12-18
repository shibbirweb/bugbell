use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use ureq::Agent;

use crate::config::settings::Settings;
use crate::models::issue::Issue;
use crate::support::errors::AppError;

/// Where the assigned issues come from: the Sentry REST API in the app, a fake in tests.
pub trait IssueSource {
    fn fetch_assigned(&self, settings: &Settings, token: &str) -> Result<Vec<Issue>, AppError>;
}

/// Lists the token user's unresolved assigned issues through the Sentry REST API. Only sends GET requests.
pub struct SentryClient {
    agent: Agent,
}

impl SentryClient {
    pub fn new() -> SentryClient {
        let config = Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            .user_agent(concat!("bugbell/", env!("CARGO_PKG_VERSION")))
            .build();
        SentryClient {
            agent: Agent::new_with_config(config),
        }
    }
}

impl Default for SentryClient {
    fn default() -> SentryClient {
        SentryClient::new()
    }
}

impl IssueSource for SentryClient {
    fn fetch_assigned(&self, settings: &Settings, token: &str) -> Result<Vec<Issue>, AppError> {
        let org_slug = settings.org_slug.trim();
        if org_slug.is_empty() {
            return Err(AppError::MissingOrgSlug);
        }
        let issues_url = format!(
            "{}/api/0/organizations/{}/issues/",
            settings.sentry_base_url.trim().trim_end_matches('/'),
            encode_path_segment(org_slug),
        );
        let max_pages = 5;
        let mut issues = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..max_pages {
            let page = self.fetch_page(&issues_url, org_slug, token, cursor.as_deref())?;
            issues.extend(page.issues);
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        Ok(issues)
    }
}

struct IssuePage {
    issues: Vec<Issue>,
    next_cursor: Option<String>,
}

impl SentryClient {
    fn fetch_page(
        &self,
        issues_url: &str,
        org_slug: &str,
        token: &str,
        cursor: Option<&str>,
    ) -> Result<IssuePage, AppError> {
        let mut request = self
            .agent
            .get(issues_url)
            .header("Authorization", format!("Bearer {token}"))
            .query("query", "is:unresolved assigned:me")
            .query("statsPeriod", "90d")
            .query("limit", "100");
        if let Some(cursor) = cursor {
            request = request.query("cursor", cursor);
        }
        let mut response = request.call().map_err(|error| AppError::SentryNetwork {
            message: error.to_string(),
        })?;
        match response.status().as_u16() {
            200 => {}
            401 => return Err(AppError::SentryTokenRejected),
            403 => return Err(AppError::SentryMissingScope),
            404 => {
                return Err(AppError::SentryOrgNotFound {
                    org_slug: org_slug.to_string(),
                });
            }
            status => return Err(AppError::SentryStatus { status }),
        }
        let next_cursor = response
            .headers()
            .get("link")
            .and_then(|link_header| link_header.to_str().ok())
            .and_then(next_page_cursor);
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|error| AppError::SentryNetwork {
                message: error.to_string(),
            })?;
        Ok(IssuePage {
            issues: parse_issues(&body)?,
            next_cursor,
        })
    }
}

/// The issue list JSON must be an array; an item that cannot be read, or has no id, is skipped so one odd issue never
/// hides the others.
fn parse_issues(body: &str) -> Result<Vec<Issue>, AppError> {
    let items: Vec<Value> = serde_json::from_str(body).map_err(|error| AppError::SentryResponse {
        message: error.to_string(),
    })?;
    Ok(items
        .into_iter()
        .filter_map(|item| serde_json::from_value::<SentryIssueJson>(item).ok())
        .filter_map(SentryIssueJson::into_issue)
        .collect())
}

/// Sentry always sends a `rel="next"` link; it only has more issues when that link says `results="true"`. The cursor
/// is reused on Bugbell's own URL, so the token never goes to a host taken from a response.
fn next_page_cursor(link_header: &str) -> Option<String> {
    for link in link_header.split(", <") {
        let mut is_next = false;
        let mut has_results = false;
        let mut cursor = None;
        for attribute in link.split(';').skip(1) {
            let Some((name, value)) = attribute.split_once('=') else {
                continue;
            };
            let value = value.trim().trim_matches('"');
            match name.trim() {
                "rel" => is_next = value == "next",
                "results" => has_results = value == "true",
                "cursor" => cursor = Some(value.to_string()),
                _ => {}
            }
        }
        if is_next {
            if has_results {
                return cursor.filter(|cursor| !cursor.is_empty());
            }
            return None;
        }
    }
    None
}

fn encode_path_segment(segment: &str) -> String {
    let mut encoded = String::new();
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// One issue as the Sentry API sends it. A missing key or a value of an unexpected type becomes `None`, so one odd
/// field never drops the issue or fails the fetch.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SentryIssueJson {
    #[serde(deserialize_with = "lenient")]
    id: Option<LooseText>,
    #[serde(deserialize_with = "lenient")]
    short_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    title: Option<String>,
    #[serde(deserialize_with = "lenient")]
    culprit: Option<String>,
    #[serde(deserialize_with = "lenient")]
    permalink: Option<String>,
    #[serde(deserialize_with = "lenient")]
    level: Option<String>,
    #[serde(deserialize_with = "lenient")]
    count: Option<LooseText>,
    #[serde(deserialize_with = "lenient")]
    user_count: Option<LooseText>,
    #[serde(deserialize_with = "lenient")]
    first_seen: Option<String>,
    #[serde(deserialize_with = "lenient")]
    last_seen: Option<String>,
    #[serde(deserialize_with = "lenient")]
    project: Option<SentryProjectJson>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct SentryProjectJson {
    #[serde(deserialize_with = "lenient")]
    slug: Option<String>,
}

fn lenient<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// Sentry sends `id` and `count` as strings and `userCount` as a number; accept either.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum LooseText {
    Text(String),
    Number(u64),
}

impl LooseText {
    fn into_text(self) -> String {
        match self {
            LooseText::Text(text) => text,
            LooseText::Number(number) => number.to_string(),
        }
    }

    fn into_number(self) -> Option<u64> {
        match self {
            LooseText::Text(text) => text.trim().parse().ok(),
            LooseText::Number(number) => Some(number),
        }
    }
}

impl SentryIssueJson {
    fn into_issue(self) -> Option<Issue> {
        let issue_id = self
            .id
            .map(LooseText::into_text)
            .filter(|issue_id| !issue_id.is_empty())?;
        Some(Issue {
            id: issue_id,
            short_id: self.short_id.unwrap_or_default(),
            title: self.title.unwrap_or_default(),
            culprit: self.culprit,
            project: self.project.and_then(|project| project.slug).unwrap_or_default(),
            permalink: self.permalink.unwrap_or_default(),
            level: self.level,
            count: self.count.and_then(LooseText::into_number),
            user_count: self.user_count.and_then(LooseText::into_number),
            first_seen: self.first_seen,
            last_seen: self.last_seen,
        })
    }
}
