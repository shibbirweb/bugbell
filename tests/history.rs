use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use app::actions::describe_session::describe_session;
use app::config::settings::{OpenClaudeIn, ProjectMapping, Settings};
use app::models::history::{History, StartedSession};
use app::models::issue::{AppState, IssueStatus};
use app::services::watcher::{Watcher, WatcherServices};
use app::support::action::Action;
use app::testing::{
    FakeDesktopLauncher, FakeIssueSource, FakeLauncher, FakeLinkOpener, FakeNotifier, FakeSecretStore, TempDir,
    sample_issue, sample_person,
};

const DAY: i64 = 24 * 60 * 60;

fn session(template: &str, started_at: i64, opened_in: OpenClaudeIn) -> StartedSession {
    StartedSession {
        started_at,
        template: template.to_string(),
        opened_in,
    }
}

fn started_at(sessions: &[StartedSession]) -> Vec<i64> {
    sessions.iter().map(|session| session.started_at).collect()
}

fn watcher_in(temp: &TempDir) -> Watcher {
    let repo_path = temp.path().join("repo");
    fs::create_dir_all(&repo_path).unwrap();
    let settings = Settings {
        projects: vec![ProjectMapping {
            sentry_project: "web-backend".to_string(),
            repo_path,
        }],
        ..Settings::default()
    };
    let services = WatcherServices {
        issue_source: Arc::new(FakeIssueSource::default()),
        secret_store: Arc::new(FakeSecretStore::default()),
        notifier: Arc::new(FakeNotifier::default()),
        launcher: Arc::new(FakeLauncher::default()),
        desktop_launcher: Arc::new(FakeDesktopLauncher::default()),
        link_opener: Arc::new(FakeLinkOpener::default()),
    };
    Watcher::new(data_dir(temp), settings, services)
}

fn data_dir(temp: &TempDir) -> PathBuf {
    temp.path().join("data")
}

#[test]
fn a_session_is_described_by_template_time_and_app() {
    let now = 1_766_000_000;
    let two_days_ago = session("Fix it", now - 2 * DAY, OpenClaudeIn::Terminal);
    let just_now = session("My own", now, OpenClaudeIn::ClaudeDesktop);

    assert_eq!(describe_session(&two_days_ago, now), "Fix it, 2 days ago, terminal");
    assert_eq!(describe_session(&just_now, now), "My own, just now, Claude Desktop");
}

#[test]
fn the_last_20_sessions_of_each_issue_are_kept_newest_first() {
    let mut history = History::default();
    for started_at in 1..=25 {
        history.add("1", session("Fix it", started_at, OpenClaudeIn::Terminal));
    }
    history.add("2", session("Fix it", 7, OpenClaudeIn::Terminal));

    let expected: Vec<i64> = (6..=25).rev().collect();
    assert_eq!(started_at(&history.of("1")), expected);
    assert_eq!(started_at(&history.of("2")), [7]);
    assert!(history.of("3").is_empty());
}

#[test]
fn sessions_older_than_180_days_are_dropped() {
    let now = 1_766_000_000;
    let mut history = History::default();
    history.add("1", session("Fix it", now - 180 * DAY - 1, OpenClaudeIn::Terminal));
    history.add("1", session("Fix it", now - 180 * DAY, OpenClaudeIn::Terminal));
    history.add("2", session("Fix it", now - 181 * DAY, OpenClaudeIn::Terminal));

    history.forget_old(now);

    assert_eq!(started_at(&history.of("1")), [now - 180 * DAY]);
    assert!(history.of("2").is_empty());
    history.forget_old(now + DAY);
    assert!(history.is_empty());
}

#[test]
fn every_start_is_remembered_and_later_and_ignore_are_not() {
    let temp = TempDir::new("history-starts");
    let mut watcher = watcher_in(&temp);
    watcher.apply_poll(Ok(vec![sample_issue("1")]), 100);
    watcher
        .apply_action("1", Action::Fix, Some("A secret prompt"), Some("A secret note"), 200)
        .unwrap();
    watcher
        .apply_template_in("1", "plan", OpenClaudeIn::ClaudeDesktop, None, None, 300)
        .unwrap();
    watcher.apply_action("1", Action::Later, None, None, 400).unwrap();
    watcher.apply_action("1", Action::Ignore, None, None, 500).unwrap();

    assert_eq!(
        watcher.started_sessions("1").unwrap(),
        [
            session("Investigate and plan", 300, OpenClaudeIn::ClaudeDesktop),
            session("Fix it", 200, OpenClaudeIn::Terminal),
        ]
    );
    let state_text = fs::read_to_string(data_dir(&temp).join("state.json")).unwrap();
    assert!(!state_text.contains("secret"), "{state_text}");
}

#[test]
fn a_start_that_failed_is_not_remembered() {
    let temp = TempDir::new("history-failed");
    let mut watcher = watcher_in(&temp);
    watcher.apply_poll(Ok(vec![sample_issue("1")]), 100);
    watcher.update_settings(Settings::default());

    assert!(watcher.apply_action("1", Action::Fix, None, None, 200).is_err());

    assert!(watcher.started_sessions("1").unwrap().is_empty());
}

#[test]
fn the_history_survives_when_the_issue_leaves_the_list_and_comes_back() {
    let temp = TempDir::new("history-comes-back");
    let mut watcher = watcher_in(&temp);
    watcher.apply_poll(Ok(vec![sample_issue("1")]), 100);
    watcher.apply_action("1", Action::Fix, None, None, 200).unwrap();

    watcher.apply_poll(Ok(Vec::new()), 300);
    assert!(!AppState::load(&data_dir(&temp)).unwrap().issues.contains_key("1"));
    watcher.apply_poll(Ok(vec![sample_issue("1")]), 400);

    assert_eq!(started_at(&watcher.started_sessions("1").unwrap()), [200]);
    watcher.apply_poll(Ok(vec![sample_issue("1")]), 200 + 181 * DAY);
    assert!(watcher.started_sessions("1").unwrap().is_empty());
}

#[test]
fn a_start_for_someone_elses_issue_saves_no_more_than_its_id() {
    let temp = TempDir::new("history-elsewhere");
    let watcher = watcher_in(&temp);
    let mut others_issue = sample_issue("50");
    others_issue.assignee = Some(sample_person("Robin Vale"));

    watcher
        .open_sentry_issue(&others_issue, "fix", OpenClaudeIn::Terminal, None, None, 300)
        .unwrap();

    assert_eq!(
        watcher.started_sessions("50").unwrap(),
        [session("Fix it", 300, OpenClaudeIn::Terminal)]
    );
    let state_text = fs::read_to_string(data_dir(&temp).join("state.json")).unwrap();
    assert!(!state_text.contains("Robin"), "{state_text}");
    assert!(!state_text.contains("WEB-50"), "{state_text}");
}

#[test]
fn a_state_file_from_before_the_history_loads_and_gains_nothing_by_loading() {
    let temp = TempDir::new("history-old-file");
    fs::create_dir_all(data_dir(&temp)).unwrap();
    fs::write(
        data_dir(&temp).join("state.json"),
        r#"{"baselined": true, "issues": {"1": {"short_id": "WEB-1", "status": "opened", "first_seen_by_app": 100}}}"#,
    )
    .unwrap();

    let state = AppState::load(&data_dir(&temp)).unwrap();

    assert!(state.history.is_empty());
    assert!(state.held_issues.is_empty());
    assert_eq!(state.issues["1"].status, IssueStatus::Opened);
    assert_eq!(state.issues["1"].substatus, None);
    state.save(&data_dir(&temp)).unwrap();
    let state_text = fs::read_to_string(data_dir(&temp).join("state.json")).unwrap();
    for new_key in ["history", "held_issues", "substatus"] {
        assert!(!state_text.contains(new_key), "{state_text}");
    }
}

#[test]
fn two_writers_keep_each_others_sessions() {
    let temp = TempDir::new("history-two-writers");
    let mut first = watcher_in(&temp);
    first.apply_poll(Ok(vec![sample_issue("1"), sample_issue("2")]), 100);
    let writers: Vec<_> = ["1", "2"]
        .into_iter()
        .map(|issue_id| {
            let mut watcher = watcher_in(&temp);
            std::thread::spawn(move || {
                for started_at in 200..210 {
                    watcher
                        .apply_action(issue_id, Action::Fix, None, None, started_at)
                        .unwrap();
                }
            })
        })
        .collect();
    for writer in writers {
        writer.join().unwrap();
    }

    assert_eq!(first.started_sessions("1").unwrap().len(), 10);
    assert_eq!(first.started_sessions("2").unwrap().len(), 10);
}
