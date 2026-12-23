use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use ureq::Agent;

use crate::actions::filter_issues::{IssueListing, sentry_query};
use crate::actions::quote_sentry_data::clean_line;
use crate::config::settings::Settings;
use crate::models::event::Event;
use crate::models::issue::{Assignee, AssigneeKind, Issue, Priority, SentryStatus, Substatus};
use crate::services::sentry_event::parse_event;
use crate::support::errors::AppError;

/// Where the issues come from: the Sentry REST API in the app, a fake in tests.
pub trait IssueSource {
    /// Every unresolved issue assigned to the token's user, for the background check.
    fn fetch_assigned(&self, settings: &Settings, token: &str) -> Result<Vec<Issue>, AppError>;

    /// One page of a list only the Issue window shows; `cursor` comes from the page before.
    fn fetch_page(
        &self,
        settings: &Settings,
        token: &str,
        listing: &IssueListing,
        cursor: Option<&str>,
    ) -> Result<IssuePage, AppError>;

    /// One issue as it is now.
    fn fetch_issue(&self, settings: &Settings, token: &str, issue_id: &str) -> Result<Issue, AppError>;

    /// The issue's latest event.
    fn fetch_latest_event(&self, settings: &Settings, token: &str, issue_id: &str) -> Result<Event, AppError>;

    /// The names of the organization's environments, without the hidden ones.
    fn fetch_environments(&self, settings: &Settings, token: &str) -> Result<Vec<String>, AppError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IssuePage {
    pub issues: Vec<Issue>,
    pub next_cursor: Option<String>,
}

/// Reads issues and events through the Sentry REST API. Only sends GET requests.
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
        let max_pages = 5;
        let mut issues = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..max_pages {
            let mut query = vec![
                ("query", "is:unresolved assigned:me".to_string()),
                ("statsPeriod", "90d".to_string()),
                ("limit", "100".to_string()),
            ];
            query.extend(cursor.map(|cursor| ("cursor", cursor)));
            let page = self.get_issues(settings, token, query, org_not_found(settings))?;
            issues.extend(page.issues);
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        Ok(issues)
    }

    fn fetch_page(
        &self,
        settings: &Settings,
        token: &str,
        listing: &IssueListing,
        cursor: Option<&str>,
    ) -> Result<IssuePage, AppError> {
        let Some(sentry_query) = sentry_query(listing, settings) else {
            return Ok(IssuePage::default());
        };
        let mut query = vec![
            ("query", sentry_query.search_text),
            ("statsPeriod", "90d".to_string()),
            ("sort", sentry_query.sort.to_string()),
            ("limit", settings.issues_per_load.to_string()),
        ];
        // Sentry answers with HTTP 404 for an environment it does not know.
        let not_found = if sentry_query.environments.is_empty() {
            org_not_found(settings)
        } else {
            AppError::SentryEnvironmentNotFound
        };
        query.extend(sentry_query.projects.into_iter().map(|project| ("project", project)));
        let environments = sentry_query.environments.into_iter();
        query.extend(environments.map(|environment| ("environment", environment)));
        query.extend(cursor.map(|cursor| ("cursor", cursor.to_string())));
        self.get_issues(settings, token, query, not_found)
    }

    fn fetch_issue(&self, settings: &Settings, token: &str, issue_id: &str) -> Result<Issue, AppError> {
        let path = format!("{}/", encode_path_segment(issue_id));
        let query = vec![("collapse", "release".to_string()), ("collapse", "tags".to_string())];
        let answer = self.get(settings, token, &path, query, AppError::SentryIssueNotFound)?;
        let issue = serde_json::from_str::<SentryIssueJson>(&answer.body)
            .map_err(|error| AppError::SentryResponse {
                message: error.to_string(),
            })?
            .into_issue()
            .ok_or_else(|| AppError::SentryResponse {
                message: "the issue has no id".to_string(),
            })?;
        // Sentry answers for a merged issue with the one it was merged into.
        if issue.id != issue_id {
            return Err(AppError::SentryIssueMerged {
                short_id: issue.short_id,
            });
        }
        Ok(issue)
    }

    fn fetch_latest_event(&self, settings: &Settings, token: &str, issue_id: &str) -> Result<Event, AppError> {
        let path = format!("{}/events/latest/", encode_path_segment(issue_id));
        let query = vec![("collapse", "adjacentEvents".to_string())];
        let answer = self.get(settings, token, &path, query, AppError::SentryNoEvent)?;
        parse_event(&answer.body)
    }

    fn fetch_environments(&self, settings: &Settings, token: &str) -> Result<Vec<String>, AppError> {
        let query = vec![("visibility", "visible".to_string())];
        let answer = self.get_below_organization(settings, token, "environments/", query, org_not_found(settings))?;
        parse_environments(&answer.body)
    }
}

pub(super) struct SentryAnswer {
    pub(super) body: String,
    next_cursor: Option<String>,
}

impl SentryClient {
    fn get_issues(
        &self,
        settings: &Settings,
        token: &str,
        query: Vec<(&'static str, String)>,
        not_found: AppError,
    ) -> Result<IssuePage, AppError> {
        let answer = self.get(settings, token, "", query, not_found)?;
        Ok(IssuePage {
            issues: parse_issues(&answer.body)?,
            next_cursor: answer.next_cursor,
        })
    }

    /// One GET request below the organization's issues. `not_found` is what HTTP 404 means for it.
    fn get(
        &self,
        settings: &Settings,
        token: &str,
        path: &str,
        query: Vec<(&'static str, String)>,
        not_found: AppError,
    ) -> Result<SentryAnswer, AppError> {
        self.get_below_organization(settings, token, &format!("issues/{path}"), query, not_found)
    }

    pub(super) fn get_below_organization(
        &self,
        settings: &Settings,
        token: &str,
        path: &str,
        query: Vec<(&'static str, String)>,
        not_found: AppError,
    ) -> Result<SentryAnswer, AppError> {
        let org_slug = settings.org_slug.trim();
        if org_slug.is_empty() {
            return Err(AppError::MissingOrgSlug);
        }
        let api_path = format!("organizations/{}/{path}", encode_path_segment(org_slug));
        self.get_from_api(settings, token, &api_path, query, not_found)
    }

    pub(super) fn get_from_api(
        &self,
        settings: &Settings,
        token: &str,
        api_path: &str,
        query: Vec<(&'static str, String)>,
        not_found: AppError,
    ) -> Result<SentryAnswer, AppError> {
        let request_url = format!(
            "{}/api/0/{api_path}",
            settings.sentry_base_url.trim().trim_end_matches('/'),
        );
        let mut request = self
            .agent
            .get(&request_url)
            .header("Authorization", format!("Bearer {token}"));
        for (name, value) in query {
            request = request.query(name, value);
        }
        let mut response = request.call().map_err(|error| AppError::SentryNetwork {
            message: error.to_string(),
        })?;
        match response.status().as_u16() {
            200 => {}
            400 => {
                let body = response.body_mut().read_to_string().unwrap_or_default();
                return Err(AppError::SentryQueryRefused {
                    reason: refusal_reason(&body),
                });
            }
            401 => return Err(AppError::SentryTokenRejected),
            403 => return Err(AppError::SentryMissingScope),
            404 => return Err(not_found),
            429 => {
                let resets_at = response
                    .headers()
                    .get("x-sentry-rate-limit-reset")
                    .and_then(|reset| reset.to_str().ok())
                    .and_then(|reset| reset.trim().parse().ok());
                return Err(AppError::SentryRateLimited { resets_at });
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
        Ok(SentryAnswer { body, next_cursor })
    }
}

fn org_not_found(settings: &Settings) -> AppError {
    AppError::SentryOrgNotFound {
        org_slug: settings.org_slug.trim().to_string(),
    }
}

/// What Sentry says is wrong with a request, on one line. Empty when it does not say.
fn refusal_reason(body: &str) -> String {
    let answer: Value = serde_json::from_str(body).unwrap_or_default();
    let reason = answer.get("detail").and_then(Value::as_str).unwrap_or_default();
    clean_line(reason, 300)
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

/// An environment without a name is left out: nobody could tell what it is.
fn parse_environments(body: &str) -> Result<Vec<String>, AppError> {
    let items: Vec<Value> = serde_json::from_str(body).map_err(|error| AppError::SentryResponse {
        message: error.to_string(),
    })?;
    Ok(items
        .iter()
        .filter_map(|item| item.get("name").and_then(Value::as_str))
        .filter(|name| !name.trim().is_empty())
        .map(str::to_string)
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

pub(super) fn encode_path_segment(segment: &str) -> String {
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
    priority: Option<Priority>,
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
    #[serde(deserialize_with = "lenient")]
    status: Option<SentryStatus>,
    #[serde(deserialize_with = "lenient")]
    substatus: Option<Substatus>,
    #[serde(deserialize_with = "lenient")]
    assigned_to: Option<SentryAssigneeJson>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct SentryProjectJson {
    #[serde(deserialize_with = "lenient")]
    slug: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct SentryAssigneeJson {
    #[serde(rename = "type", deserialize_with = "lenient")]
    kind: Option<AssigneeKind>,
    #[serde(deserialize_with = "lenient")]
    id: Option<LooseText>,
    #[serde(deserialize_with = "lenient")]
    name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    email: Option<String>,
}

impl SentryAssigneeJson {
    /// `None`, so unassigned, when Sentry sent neither a name nor an email.
    fn into_assignee(self) -> Option<Assignee> {
        let email = self.email.filter(|email| !email.trim().is_empty());
        let name = self
            .name
            .filter(|name| !name.trim().is_empty())
            .or_else(|| email.clone())?;
        Some(Assignee {
            kind: self.kind.unwrap_or(AssigneeKind::User),
            id: self.id.map(LooseText::into_text).unwrap_or_default(),
            name,
            email,
        })
    }
}

pub(super) fn lenient<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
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
            priority: self.priority,
            count: self.count.and_then(LooseText::into_number),
            user_count: self.user_count.and_then(LooseText::into_number),
            first_seen: self.first_seen,
            last_seen: self.last_seen,
            sentry_status: self.status,
            substatus: self.substatus,
            assignee: self.assigned_to.and_then(SentryAssigneeJson::into_assignee),
        })
    }
}
