use crate::actions::load_issue_details::{DetailAnswer, DetailQuery, EventChoice};
use crate::config::settings::Settings;
use crate::services::sentry::{SentryClient, encode_path_segment};
use crate::services::sentry_details_json::{
    parse_attachments, parse_event_details, parse_feedback, parse_issue_details, parse_suspect_commits,
    parse_tag_spreads,
};
use crate::support::errors::AppError;

/// Where the Details tab gets its data. It is apart from `IssueSource`, which also serves the background check, the
/// prompts and the MCP server, so none of those can reach what this returns.
pub trait DetailsSource {
    fn fetch_details(
        &self,
        settings: &Settings,
        token: &str,
        issue_id: &str,
        project: &str,
        query: &DetailQuery,
    ) -> Result<DetailAnswer, AppError>;
}

impl DetailsSource for SentryClient {
    /// One GET request. What an issue may simply not have (tags, feedback, attachments, suspect commits) is empty when
    /// Sentry answers with HTTP 404.
    fn fetch_details(
        &self,
        settings: &Settings,
        token: &str,
        issue_id: &str,
        project: &str,
        query: &DetailQuery,
    ) -> Result<DetailAnswer, AppError> {
        let issue_path = format!("issues/{}", encode_path_segment(issue_id));
        let get = |path: String, not_found: AppError| -> Result<String, AppError> {
            let answer = self.get_below_organization(settings, token, &path, Vec::new(), not_found)?;
            Ok(answer.body)
        };
        let get_optional = |path: String| match get(path, AppError::SentryIssueNotFound) {
            Err(AppError::SentryIssueNotFound) => Ok("[]".to_string()),
            answer => answer,
        };
        match query {
            DetailQuery::Issue => {
                let body = get(format!("{issue_path}/"), AppError::SentryIssueNotFound)?;
                parse_issue_details(&body).map(|issue| DetailAnswer::Issue(Box::new(issue)))
            }
            DetailQuery::Event(event_choice) => {
                let event_name = match event_choice {
                    EventChoice::Latest => "latest".to_string(),
                    EventChoice::Oldest => "oldest".to_string(),
                    EventChoice::Exact(event_id) => encode_path_segment(event_id),
                };
                let body = get(format!("{issue_path}/events/{event_name}/"), AppError::SentryNoEvent)?;
                parse_event_details(&body).map(|event| DetailAnswer::Event(Box::new(event)))
            }
            DetailQuery::TagSpreads => {
                let body = get_optional(format!("{issue_path}/tags/"))?;
                parse_tag_spreads(&body).map(DetailAnswer::TagSpreads)
            }
            DetailQuery::Feedback => {
                let body = get_optional(format!("{issue_path}/user-reports/"))?;
                parse_feedback(&body).map(DetailAnswer::Feedback)
            }
            DetailQuery::Attachments => {
                let body = get_optional(format!("{issue_path}/attachments/"))?;
                parse_attachments(&body).map(DetailAnswer::Attachments)
            }
            DetailQuery::SuspectCommits { event_id } => {
                let path = format!(
                    "projects/{}/{}/events/{}/committers/",
                    encode_path_segment(settings.org_slug.trim()),
                    encode_path_segment(project),
                    encode_path_segment(event_id),
                );
                let body = match self.get_from_api(settings, token, &path, Vec::new(), AppError::SentryNoEvent) {
                    Ok(answer) => answer.body,
                    Err(AppError::SentryNoEvent) => return Ok(DetailAnswer::SuspectCommits(Vec::new())),
                    Err(error) => return Err(error),
                };
                parse_suspect_commits(&body).map(DetailAnswer::SuspectCommits)
            }
        }
    }
}
