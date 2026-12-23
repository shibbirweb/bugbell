use std::sync::Mutex;

use app::actions::check_connection::{check_connection, connection_message};
use app::actions::filter_issues::IssueListing;
use app::config::settings::Settings;
use app::models::event::Event;
use app::models::issue::Issue;
use app::services::sentry::{IssuePage, IssueSource};
use app::support::errors::AppError;
use app::testing::{FakeIssueSource, FakeSecretStore, sample_issue};

/// Remembers the token each fetch was made with.
#[derive(Default)]
struct TokenRecordingSource {
    tokens: Mutex<Vec<String>>,
}

impl IssueSource for TokenRecordingSource {
    fn fetch_assigned(&self, _settings: &Settings, token: &str) -> Result<Vec<Issue>, AppError> {
        self.tokens.lock().unwrap().push(token.to_string());
        Ok(vec![sample_issue("1")])
    }

    fn fetch_page(
        &self,
        _settings: &Settings,
        _token: &str,
        _listing: &IssueListing,
        _cursor: Option<&str>,
    ) -> Result<IssuePage, AppError> {
        Ok(IssuePage::default())
    }

    fn fetch_issue(&self, _settings: &Settings, _token: &str, _issue_id: &str) -> Result<Issue, AppError> {
        Err(AppError::SentryIssueNotFound)
    }

    fn fetch_latest_event(&self, _settings: &Settings, _token: &str, _issue_id: &str) -> Result<Event, AppError> {
        Err(AppError::SentryNoEvent)
    }

    fn fetch_environments(&self, _settings: &Settings, _token: &str) -> Result<Vec<String>, AppError> {
        Ok(Vec::new())
    }
}

fn acme_settings() -> Settings {
    Settings {
        org_slug: "acme".to_string(),
        ..Settings::default()
    }
}

fn saved_token_store() -> FakeSecretStore {
    FakeSecretStore {
        token: Mutex::new(Some("saved-token".to_string())),
    }
}

#[test]
fn a_typed_token_is_used_instead_of_the_saved_one() {
    let issue_source = TokenRecordingSource::default();

    let result = check_connection(
        &issue_source,
        &saved_token_store(),
        &acme_settings(),
        Some("typed-token"),
    );

    assert_eq!(result, Ok(1));
    assert_eq!(*issue_source.tokens.lock().unwrap(), vec!["typed-token".to_string()]);
}

#[test]
fn without_a_typed_token_the_saved_one_is_used() {
    let issue_source = TokenRecordingSource::default();

    let result = check_connection(&issue_source, &saved_token_store(), &acme_settings(), None);

    assert_eq!(result, Ok(1));
    assert_eq!(*issue_source.tokens.lock().unwrap(), vec!["saved-token".to_string()]);
}

#[test]
fn no_token_or_no_org_slug_sends_nothing() {
    let issue_source = TokenRecordingSource::default();

    assert_eq!(
        check_connection(&issue_source, &FakeSecretStore::default(), &acme_settings(), None),
        Err(AppError::NotSetUp)
    );
    assert_eq!(
        check_connection(
            &issue_source,
            &saved_token_store(),
            &Settings::default(),
            Some("typed-token")
        ),
        Err(AppError::NotSetUp)
    );
    assert!(issue_source.tokens.lock().unwrap().is_empty());
}

#[test]
fn a_failed_fetch_comes_back_as_its_error() {
    let issue_source = FakeIssueSource {
        fail_with: Some(AppError::SentryTokenRejected),
        ..FakeIssueSource::default()
    };

    let result = check_connection(&issue_source, &saved_token_store(), &acme_settings(), None);

    assert_eq!(result, Err(AppError::SentryTokenRejected));
}

#[test]
fn the_message_gives_the_count_or_the_error() {
    assert_eq!(
        connection_message(&Ok(0)),
        "Connected. No unresolved issues are assigned to you."
    );
    assert_eq!(
        connection_message(&Ok(1)),
        "Connected. 1 unresolved issue is assigned to you."
    );
    assert_eq!(
        connection_message(&Ok(4)),
        "Connected. 4 unresolved issues are assigned to you."
    );
    assert_eq!(
        connection_message(&Err(AppError::SentryTokenRejected)),
        AppError::SentryTokenRejected.to_string()
    );
}
