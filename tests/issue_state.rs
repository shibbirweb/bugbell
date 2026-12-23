use std::fs;

use app::models::issue::{AppState, IssueStatus, Priority, SentryStatus};
use app::support::action::Action;
use app::support::errors::AppError;
use app::testing::{TempDir, sample_person, sample_record};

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
fn every_launch_action_sets_opened() {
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
        assert_eq!(record.status, IssueStatus::Opened, "{action:?}");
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
        ("b", IssueStatus::Opened, 50),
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
fn assigned_issues_are_every_status_and_newest_first() {
    let state = state_with(&[
        ("a", IssueStatus::Pending, 300),
        ("b", IssueStatus::Opened, 50),
        ("c", IssueStatus::Ignored, 100),
        ("d", IssueStatus::Snoozed, 400),
    ]);

    let assigned_ids: Vec<&str> = state
        .assigned_issues()
        .into_iter()
        .map(|(issue_id, _)| issue_id)
        .collect();

    assert_eq!(assigned_ids, vec!["d", "a", "c", "b"]);
}

#[test]
fn assigned_issues_seen_together_put_the_higher_sentry_id_first() {
    let state = state_with(&[
        ("9", IssueStatus::Opened, 100),
        ("10", IssueStatus::Opened, 100),
        ("100", IssueStatus::Opened, 100),
        ("x", IssueStatus::Opened, 100),
        ("11", IssueStatus::Pending, 200),
    ]);

    let assigned_ids: Vec<&str> = state
        .assigned_issues()
        .into_iter()
        .map(|(issue_id, _)| issue_id)
        .collect();

    assert_eq!(assigned_ids, vec!["11", "x", "100", "10", "9"]);
}

#[test]
fn assigned_issues_is_empty_for_an_empty_state() {
    assert!(AppState::default().assigned_issues().is_empty());
}

#[test]
fn status_labels_match_the_issue_window() {
    let labels: Vec<&str> = [
        IssueStatus::Pending,
        IssueStatus::Snoozed,
        IssueStatus::Ignored,
        IssueStatus::Opened,
        IssueStatus::Seen,
    ]
    .into_iter()
    .map(IssueStatus::label)
    .collect();

    assert_eq!(labels, vec!["New", "Snoozed", "Ignored", "Opened", "Seen"]);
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

    state_with(&[("1", IssueStatus::Opened, 100)]).save(&data_dir).unwrap();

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

#[test]
fn with_state_saves_the_change() {
    let data_dir = TempDir::new("state-with-save");

    AppState::with_state(data_dir.path(), |state| {
        state.baselined = true;
        state
            .issues
            .insert("1".to_string(), sample_record("1", IssueStatus::Pending, 100));
        Ok(())
    })
    .unwrap();

    let state = AppState::load(data_dir.path()).unwrap();
    assert!(state.baselined);
    assert_eq!(state.issues["1"].status, IssueStatus::Pending);
    assert!(data_dir.path().join("state.lock").exists());
}

#[test]
fn with_state_saves_nothing_when_the_change_fails() {
    let data_dir = TempDir::new("state-with-fail");
    state_with(&[("1", IssueStatus::Pending, 100)])
        .save(data_dir.path())
        .unwrap();

    let result = AppState::with_state(data_dir.path(), |state| {
        state.issues.clear();
        state.mark("missing", Action::Ignore, 1_000, 30)
    });

    assert!(matches!(result, Err(AppError::UnknownIssue { .. })));
    assert!(AppState::load(data_dir.path()).unwrap().issues.contains_key("1"));
}

#[test]
fn two_threads_changing_the_state_in_a_loop_lose_no_update() {
    let data_dir = TempDir::new("state-with-threads");
    let updates_per_thread = 40;

    std::thread::scope(|scope| {
        for writer in ["a", "b"] {
            let data_dir = data_dir.path();
            scope.spawn(move || {
                for update_number in 0..updates_per_thread {
                    let issue_id = format!("{writer}-{update_number}");
                    AppState::with_state(data_dir, |state| {
                        state
                            .issues
                            .insert(issue_id.clone(), sample_record(&issue_id, IssueStatus::Pending, 100));
                        Ok(())
                    })
                    .unwrap();
                }
            });
        }
    });

    let state = AppState::load(data_dir.path()).unwrap();
    assert_eq!(state.issues.len(), 2 * updates_per_thread);
}

#[test]
fn a_state_file_from_before_level_and_counts_loads_without_them() {
    let data_dir = TempDir::new("state-older-record");
    fs::write(
        data_dir.path().join("state.json"),
        r#"{"baselined":true,"issues":{"1":{"short_id":"WEB-1","title":"TypeError: example 1","project":"web-backend","permalink":"https://acme.sentry.example/issues/1/","status":"handled","snooze_until":null,"first_seen_by_app":5}}}"#,
    )
    .unwrap();

    let state = AppState::load(data_dir.path()).unwrap();

    let record = &state.issues["1"];
    assert_eq!(record.short_id, "WEB-1");
    assert_eq!(record.level, None);
    assert_eq!(record.event_count, None);
    assert_eq!(record.user_count, None);
}

#[test]
fn level_and_counts_are_saved_when_sentry_reported_them() {
    let data_dir = TempDir::new("state-record-counts");
    let mut state = state_with(&[("1", IssueStatus::Pending, 100)]);
    let record = state.issues.get_mut("1").unwrap();
    record.level = Some("error".to_string());
    record.event_count = Some(3);
    record.user_count = Some(1);

    state.save(data_dir.path()).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(data_dir.path().join("state.json")).unwrap()).unwrap();

    assert_eq!(saved["issues"]["1"]["level"], "error");
    assert_eq!(saved["issues"]["1"]["event_count"], 3);
    assert_eq!(saved["issues"]["1"]["user_count"], 1);
    assert_eq!(AppState::load(data_dir.path()).unwrap(), state);
}

#[test]
fn handled_issues_of_an_older_state_file_become_seen_or_opened() {
    let data_dir = TempDir::new("state-older-handled");
    let record = |status: &str, first_seen_by_app: i64| {
        format!(r#"{{"short_id":"WEB","status":"{status}","first_seen_by_app":{first_seen_by_app}}}"#)
    };
    let state_text = format!(
        r#"{{"baselined":true,"issues":{{"1":{},"2":{},"3":{},"4":{}}}}}"#,
        record("handled", 5),
        record("ignored", 5),
        record("handled", 9),
        record("pending", 9),
    );
    fs::write(data_dir.path().join("state.json"), state_text).unwrap();

    let state = AppState::load(data_dir.path()).unwrap();

    assert_eq!(state.issues["1"].status, IssueStatus::Seen);
    assert_eq!(state.issues["2"].status, IssueStatus::Ignored);
    assert_eq!(state.issues["3"].status, IssueStatus::Opened);
    assert_eq!(state.issues["4"].status, IssueStatus::Pending);
    assert_eq!(state.issues["1"].assignee, None);
    assert_eq!(state.issues["1"].sentry_status, None);
    assert_eq!(state.issues["1"].first_seen, None);
    assert!(state.opened_elsewhere.is_empty());

    state.save(data_dir.path()).unwrap();
    assert_eq!(AppState::load(data_dir.path()).unwrap(), state);
}

#[test]
fn a_saved_assignee_has_no_email() {
    let data_dir = TempDir::new("state-assignee");
    let mut state = state_with(&[("1", IssueStatus::Pending, 100)]);
    state.issues.get_mut("1").unwrap().assignee = Some(sample_person("Ada Example"));

    state.save(data_dir.path()).unwrap();

    let state_text = fs::read_to_string(data_dir.path().join("state.json")).unwrap();
    assert!(!state_text.contains("example.com"), "{state_text}");
    let loaded = AppState::load(data_dir.path()).unwrap();
    assert_eq!(loaded.issues["1"].assignee.as_ref().unwrap().label(), "Ada Example");
}

#[test]
fn a_priority_is_saved_and_an_older_file_without_one_loads() {
    let data_dir = TempDir::new("state-priority");
    fs::write(
        data_dir.path().join("state.json"),
        r#"{"baselined": true, "issues": {"1": {"short_id": "WEB-1", "title": "Old", "status": "pending"}}}"#,
    )
    .unwrap();

    let mut state = AppState::load(data_dir.path()).unwrap();
    assert_eq!(state.issues["1"].priority, None);

    let record = state.issues.get_mut("1").unwrap();
    record.priority = Some(Priority::High);
    record.sentry_status = Some(SentryStatus::Archived);
    state.save(data_dir.path()).unwrap();

    let saved_text = fs::read_to_string(data_dir.path().join("state.json")).unwrap();
    assert!(saved_text.contains(r#""priority": "high""#), "{saved_text}");
    assert_eq!(AppState::load(data_dir.path()).unwrap(), state);
}
