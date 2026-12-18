use std::fs;

use app::models::issue::{AppState, IssueStatus};
use app::support::action::Action;
use app::support::errors::AppError;
use app::testing::{TempDir, sample_record};

fn state_with(records: &[(&str, IssueStatus, i64)]) -> AppState {
    let mut state = AppState {
        baselined: true,
        ..AppState::default()
    };
    for (issue_id, status, first_seen_by_app) in records {
        state.issues.insert(
            issue_id.to_string(),
            sample_record(issue_id, *status, *first_seen_by_app),
        );
    }
    state
}

#[test]
fn later_snoozes_until_now_plus_the_snooze_minutes() {
    let mut state = state_with(&[("1", IssueStatus::Pending, 100)]);

    state.mark("1", Action::Later, 1_000, 30).unwrap();

    let record = &state.issues["1"];
    assert_eq!(record.status, IssueStatus::Snoozed);
    assert_eq!(record.snooze_until, Some(1_000 + 30 * 60));
}

#[test]
fn ignore_sets_ignored_and_clears_the_snooze() {
    let mut state = state_with(&[("1", IssueStatus::Snoozed, 100)]);
    state.issues.get_mut("1").unwrap().snooze_until = Some(5_000);

    state.mark("1", Action::Ignore, 1_000, 30).unwrap();

    let record = &state.issues["1"];
    assert_eq!(record.status, IssueStatus::Ignored);
    assert_eq!(record.snooze_until, None);
}

#[test]
fn every_launch_action_sets_handled() {
    let launch_actions: Vec<Action> = Action::all().into_iter().filter(|action| action.is_launch()).collect();
    assert_eq!(
        launch_actions,
        vec![
            Action::VerifyReal,
            Action::ReproduceLocally,
            Action::InvestigatePlan,
            Action::Fix,
            Action::OpenSession,
        ]
    );

    for action in launch_actions {
        let mut state = state_with(&[("1", IssueStatus::Snoozed, 100)]);
        state.issues.get_mut("1").unwrap().snooze_until = Some(5_000);

        state.mark("1", action, 1_000, 30).unwrap();

        let record = &state.issues["1"];
        assert_eq!(record.status, IssueStatus::Handled, "{action:?}");
        assert_eq!(record.snooze_until, None, "{action:?}");
    }
}

#[test]
fn marking_an_unknown_issue_is_an_error() {
    let mut state = state_with(&[("1", IssueStatus::Pending, 100)]);

    let result = state.mark("9", Action::Fix, 1_000, 30);

    assert_eq!(
        result,
        Err(AppError::UnknownIssue {
            issue_id: "9".to_string(),
        })
    );
    assert_eq!(state.issues["1"].status, IssueStatus::Pending);
}

#[test]
fn pending_issues_are_only_pending_and_oldest_first() {
    let state = state_with(&[
        ("a", IssueStatus::Pending, 300),
        ("b", IssueStatus::Handled, 50),
        ("c", IssueStatus::Pending, 100),
        ("d", IssueStatus::Snoozed, 10),
        ("e", IssueStatus::Ignored, 20),
        ("f", IssueStatus::Pending, 100),
    ]);

    let pending_ids: Vec<&str> = state
        .pending_issues()
        .into_iter()
        .map(|(issue_id, _)| issue_id)
        .collect();

    assert_eq!(pending_ids, vec!["c", "f", "a"]);
}

#[test]
fn action_labels_match_the_issue_window() {
    let labels: Vec<&str> = Action::all().into_iter().map(Action::label).collect();

    assert_eq!(
        labels,
        vec![
            "Verify it's real",
            "Reproduce locally",
            "Investigate and plan",
            "Fix it",
            "Just open a session",
            "Later",
            "Ignore",
        ]
    );
}

#[test]
fn state_round_trips_through_the_state_file() {
    let data_dir = TempDir::new("state-round-trip");
    let mut state = state_with(&[("1", IssueStatus::Pending, 100), ("2", IssueStatus::Snoozed, 200)]);
    state.issues.get_mut("2").unwrap().snooze_until = Some(9_000);

    state.save(data_dir.path()).unwrap();
    let loaded = AppState::load(data_dir.path()).unwrap();

    assert_eq!(loaded, state);
    let leftover_files: Vec<String> = fs::read_dir(data_dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(leftover_files, vec!["state.json"]);
}

#[test]
fn state_file_uses_the_documented_format() {
    let data_dir = TempDir::new("state-format");
    let state = state_with(&[("123", IssueStatus::Pending, 1_766_000_000)]);

    state.save(data_dir.path()).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(data_dir.path().join("state.json")).unwrap()).unwrap();

    assert_eq!(
        saved,
        serde_json::json!({
            "baselined": true,
            "issues": {
                "123": {
                    "short_id": "WEB-123",
                    "title": "TypeError: example 123",
                    "project": "web-backend",
                    "permalink": "https://acme.sentry.example/issues/123/",
                    "status": "pending",
                    "snooze_until": null,
                    "first_seen_by_app": 1_766_000_000,
                },
            },
        })
    );
}

#[test]
fn save_creates_a_missing_data_folder() {
    let parent_dir = TempDir::new("state-new-folder");
    let data_dir = parent_dir.path().join("nested").join("data");

    state_with(&[("1", IssueStatus::Handled, 100)]).save(&data_dir).unwrap();

    assert!(data_dir.join("state.json").is_file());
}

#[test]
fn missing_state_file_gives_an_empty_state_that_is_not_baselined() {
    let data_dir = TempDir::new("state-missing");

    let loaded = AppState::load(data_dir.path()).unwrap();

    assert_eq!(loaded, AppState::default());
    assert!(!loaded.baselined);
}

#[test]
fn corrupt_state_file_is_an_error_and_is_left_untouched() {
    let data_dir = TempDir::new("state-corrupt");
    let state_path = data_dir.path().join("state.json");
    fs::write(&state_path, "{ not json").unwrap();

    let result = AppState::load(data_dir.path());

    assert!(matches!(result, Err(AppError::CorruptFile { .. })));
    assert_eq!(fs::read_to_string(&state_path).unwrap(), "{ not json");
}

#[test]
fn state_file_with_unknown_status_is_corrupt() {
    let data_dir = TempDir::new("state-bad-status");
    fs::write(
        data_dir.path().join("state.json"),
        r#"{"baselined": true, "issues": {"1": {"status": "resolved"}}}"#,
    )
    .unwrap();

    let result = AppState::load(data_dir.path());

    assert!(matches!(result, Err(AppError::CorruptFile { .. })));
}
