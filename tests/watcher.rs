use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use app::actions::build_prompt::action_instructions;
use app::actions::filter_issues::{IssueFilters, IssueListing, ListingScope};
use app::actions::sort_issues::IssueSort;
use app::config::settings::{OpenClaudeIn, ProjectMapping, Settings};
use app::config::templates::Templates;
use app::models::issue::{AppState, IssueStatus, Priority, SentryStatus};
use app::services::watcher::{
    PollOutcome, Watcher, WatcherServices, fetch_assignments, fetch_issue_page, fetch_own_matches,
};
use app::support::action::Action;
use app::support::errors::AppError;
use app::testing::{
    FakeDesktopLauncher, FakeIssueSource, FakeLauncher, FakeLinkOpener, FakeNotifier, FakeSecretStore, TempDir,
    sample_issue, sample_person,
};

struct Setup {
    temp: TempDir,
    notifier: Arc<FakeNotifier>,
    launcher: Arc<FakeLauncher>,
    desktop_launcher: Arc<FakeDesktopLauncher>,
    watcher: Watcher,
}

impl Setup {
    fn new(label: &str) -> Setup {
        Setup::with_fakes(label, FakeNotifier::default(), FakeLauncher::default())
    }

    fn with_fakes(label: &str, notifier: FakeNotifier, launcher: FakeLauncher) -> Setup {
        Setup::with_all_fakes(label, notifier, launcher, FakeDesktopLauncher::default())
    }

    fn with_desktop_launcher(label: &str, desktop_launcher: FakeDesktopLauncher) -> Setup {
        Setup::with_all_fakes(
            label,
            FakeNotifier::default(),
            FakeLauncher::default(),
            desktop_launcher,
        )
    }

    fn with_all_fakes(
        label: &str,
        notifier: FakeNotifier,
        launcher: FakeLauncher,
        desktop_launcher: FakeDesktopLauncher,
    ) -> Setup {
        let temp = TempDir::new(label);
        fs::create_dir_all(temp.path().join("repo")).unwrap();
        let notifier = Arc::new(notifier);
        let launcher = Arc::new(launcher);
        let desktop_launcher = Arc::new(desktop_launcher);
        let services = WatcherServices {
            issue_source: Arc::new(FakeIssueSource::default()),
            secret_store: Arc::new(FakeSecretStore::default()),
            notifier: notifier.clone(),
            launcher: launcher.clone(),
            desktop_launcher: desktop_launcher.clone(),
            link_opener: Arc::new(FakeLinkOpener::default()),
        };
        let settings = Settings {
            org_slug: "acme".to_string(),
            projects: vec![ProjectMapping {
                sentry_project: "web-backend".to_string(),
                repo_path: temp.path().join("repo"),
            }],
            ..Settings::default()
        };
        let watcher = Watcher::new(temp.path().join("data"), settings, services);
        Setup {
            temp,
            notifier,
            launcher,
            desktop_launcher,
            watcher,
        }
    }

    fn data_dir(&self) -> PathBuf {
        self.temp.path().join("data")
    }

    fn repo_dir(&self) -> PathBuf {
        self.temp.path().join("repo")
    }

    fn state(&self) -> AppState {
        AppState::load(&self.data_dir()).unwrap()
    }

    fn state_file_text(&self) -> String {
        fs::read_to_string(self.data_dir().join("state.json")).unwrap()
    }

    fn notified_batches(&self) -> Vec<Vec<String>> {
        self.notifier
            .notified
            .lock()
            .unwrap()
            .iter()
            .map(|batch| batch.iter().map(|issue| issue.id.clone()).collect())
            .collect()
    }

    fn launch_count(&self) -> usize {
        self.launcher.launches.lock().unwrap().len()
    }

    fn desktop_launches(&self) -> Vec<(PathBuf, String)> {
        self.desktop_launcher.launches.lock().unwrap().clone()
    }

    /// Baselines with issue 1, then a second poll brings issue 2 as pending.
    fn with_pending_issue_two(mut self) -> Setup {
        self.watcher.apply_poll(Ok(vec![sample_issue("1")]), 100);
        self.watcher
            .apply_poll(Ok(vec![sample_issue("1"), sample_issue("2")]), 200);
        self
    }

    fn prompt_files(&self) -> Vec<PathBuf> {
        match fs::read_dir(self.data_dir().join("prompts")) {
            Ok(entries) => entries.map(|entry| entry.unwrap().path()).collect(),
            Err(_) => Vec::new(),
        }
    }
}

fn io_error() -> AppError {
    AppError::Io {
        path: PathBuf::from("/nowhere"),
        message: "broken".to_string(),
    }
}

#[test]
fn first_poll_baselines_saves_and_notifies_nothing() {
    let mut setup = Setup::new("watcher-baseline");

    let outcome = setup
        .watcher
        .apply_poll(Ok(vec![sample_issue("1"), sample_issue("2")]), 100);

    assert_eq!(
        outcome,
        PollOutcome {
            pending_count: 0,
            last_error: None,
        }
    );
    let state = setup.state();
    assert!(state.baselined);
    assert_eq!(state.issues.len(), 2);
    assert!(setup.notified_batches().is_empty());
}

#[test]
fn new_issue_after_baseline_is_saved_as_pending_and_notified_once() {
    let mut setup = Setup::new("watcher-new");
    setup.watcher.apply_poll(Ok(vec![sample_issue("1")]), 100);

    let outcome = setup
        .watcher
        .apply_poll(Ok(vec![sample_issue("1"), sample_issue("2")]), 200);

    assert_eq!(
        outcome,
        PollOutcome {
            pending_count: 1,
            last_error: None,
        }
    );
    assert_eq!(setup.state().issues["2"].status, IssueStatus::Pending);
    assert_eq!(setup.notified_batches(), vec![vec!["2".to_string()]]);
}

#[test]
fn poll_with_nothing_new_does_not_notify() {
    let mut setup = Setup::new("watcher-quiet").with_pending_issue_two();

    let outcome = setup
        .watcher
        .apply_poll(Ok(vec![sample_issue("1"), sample_issue("2")]), 300);

    assert_eq!(outcome.pending_count, 1);
    assert_eq!(setup.notified_batches().len(), 1);
}

#[test]
fn failed_fetch_changes_no_state_and_notifies_nothing() {
    let mut setup = Setup::new("watcher-failed").with_pending_issue_two();
    let state_before = setup.state_file_text();
    let failing_source = FakeIssueSource {
        issues: vec![sample_issue("3")],
        fail_with: Some(io_error()),
        ..FakeIssueSource::default()
    };
    let secret_store = FakeSecretStore::default();
    *secret_store.token.lock().unwrap() = Some("test-token".to_string());
    let fetch_result = fetch_assignments(&failing_source, &secret_store, setup.watcher.settings());

    let outcome = setup.watcher.apply_poll(fetch_result, 300);

    assert_eq!(
        outcome,
        PollOutcome {
            pending_count: 1,
            last_error: Some("cannot access /nowhere: broken".to_string()),
        }
    );
    assert_eq!(setup.state_file_text(), state_before);
    assert_eq!(setup.notified_batches().len(), 1);
}

#[test]
fn corrupt_state_file_is_reported_and_left_alone() {
    let mut setup = Setup::new("watcher-corrupt");
    fs::create_dir_all(setup.data_dir()).unwrap();
    fs::write(setup.data_dir().join("state.json"), "{ not json").unwrap();

    let outcome = setup.watcher.apply_poll(Ok(vec![sample_issue("1")]), 100);

    assert_eq!(outcome.pending_count, 0);
    assert!(outcome.last_error.unwrap().contains("is not valid"));
    assert_eq!(setup.state_file_text(), "{ not json");
    assert!(setup.notified_batches().is_empty());
}

#[test]
fn failed_notification_still_saves_the_state_and_reports_the_error() {
    let notifier = FakeNotifier {
        fail_with: Some(io_error()),
        ..FakeNotifier::default()
    };
    let mut setup = Setup::with_fakes("watcher-notify-fails", notifier, FakeLauncher::default());
    setup.watcher.apply_poll(Ok(vec![sample_issue("1")]), 100);

    let outcome = setup
        .watcher
        .apply_poll(Ok(vec![sample_issue("1"), sample_issue("2")]), 200);

    assert_eq!(outcome.pending_count, 1);
    assert_eq!(outcome.last_error, Some("cannot access /nowhere: broken".to_string()));
    assert_eq!(setup.state().issues["2"].status, IssueStatus::Pending);
}

#[test]
fn fetch_needs_an_org_slug_and_a_token() {
    let issue_source = FakeIssueSource {
        issues: vec![sample_issue("1")],
        fail_with: None,
        ..FakeIssueSource::default()
    };
    let secret_store = FakeSecretStore::default();
    let mut settings = Settings {
        org_slug: "acme".to_string(),
        ..Settings::default()
    };

    assert_eq!(
        fetch_assignments(&issue_source, &secret_store, &settings),
        Err(AppError::NotSetUp)
    );

    *secret_store.token.lock().unwrap() = Some(String::new());
    assert_eq!(
        fetch_assignments(&issue_source, &secret_store, &settings),
        Err(AppError::NotSetUp)
    );

    *secret_store.token.lock().unwrap() = Some("test-token".to_string());
    assert_eq!(
        fetch_assignments(&issue_source, &secret_store, &settings),
        Ok(vec![sample_issue("1")])
    );

    settings.org_slug = "  ".to_string();
    assert_eq!(
        fetch_assignments(&issue_source, &secret_store, &settings),
        Err(AppError::NotSetUp)
    );
    assert_eq!(
        AppError::NotSetUp.to_string(),
        "Set up in Settings: add the Sentry token and org slug"
    );
}

#[test]
fn watcher_fetch_now_uses_its_own_services() {
    let setup = Setup::new("watcher-fetch-now");

    assert_eq!(setup.watcher.fetch_now(), Err(AppError::NotSetUp));
}

#[test]
fn later_snoozes_without_launching() {
    let mut setup = Setup::new("watcher-later").with_pending_issue_two();

    setup
        .watcher
        .apply_action("2", Action::Later, None, None, 1_000)
        .unwrap();

    let state = setup.state();
    let record = &state.issues["2"];
    assert_eq!(record.status, IssueStatus::Snoozed);
    assert_eq!(record.snooze_until, Some(1_000 + 30 * 60));
    assert_eq!(setup.launch_count(), 0);
    assert!(setup.prompt_files().is_empty());
}

#[test]
fn ignore_ignores_without_launching() {
    let mut setup = Setup::new("watcher-ignore").with_pending_issue_two();

    setup
        .watcher
        .apply_action("2", Action::Ignore, None, None, 1_000)
        .unwrap();

    assert_eq!(setup.state().issues["2"].status, IssueStatus::Ignored);
    assert_eq!(setup.launch_count(), 0);
}

#[test]
fn launch_actions_write_the_prompt_file_open_the_repo_and_mark_opened() {
    for action in Action::all().into_iter().filter(|action| action.is_launch()) {
        let mut setup = Setup::new("watcher-launch").with_pending_issue_two();

        setup.watcher.apply_action("2", action, None, None, 1_000).unwrap();

        let prompt_file = setup.data_dir().join("prompts").join("WEB-2-1000.md");
        let prompt = fs::read_to_string(&prompt_file).unwrap();
        assert!(prompt.contains(action_instructions(action).unwrap()), "{action:?}");
        assert!(prompt.contains(&format!("Repository: {}", setup.repo_dir().display())));
        assert_eq!(
            *setup.launcher.launches.lock().unwrap(),
            vec![(setup.repo_dir(), prompt_file, "claude".to_string())]
        );
        assert_eq!(setup.state().issues["2"].status, IssueStatus::Opened);
    }
}

#[test]
fn edited_prompt_replaces_the_built_one_and_keeps_the_note() {
    let mut setup = Setup::new("watcher-edited").with_pending_issue_two();

    setup
        .watcher
        .apply_action("2", Action::Fix, Some("My own words."), Some("Be brief."), 1_000)
        .unwrap();

    let prompt = fs::read_to_string(setup.data_dir().join("prompts").join("WEB-2-1000.md")).unwrap();
    assert_eq!(prompt, "My own words.\n\nNote from me:\nBe brief.");
}

#[test]
fn blank_edited_prompt_falls_back_to_the_built_one() {
    let mut setup = Setup::new("watcher-blank-edit").with_pending_issue_two();

    setup
        .watcher
        .apply_action("2", Action::OpenSession, Some("  \n"), None, 1_000)
        .unwrap();

    let prompt = fs::read_to_string(setup.data_dir().join("prompts").join("WEB-2-1000.md")).unwrap();
    assert!(prompt.starts_with("Sentry issue WEB-2"));
}

#[test]
fn unmapped_project_is_a_clear_error_and_changes_nothing() {
    let mut setup = Setup::new("watcher-unmapped").with_pending_issue_two();
    let mut settings = setup.watcher.settings().clone();
    settings.projects.clear();
    setup.watcher.update_settings(settings);
    let state_before = setup.state_file_text();

    let result = setup.watcher.apply_action("2", Action::Fix, None, None, 1_000);

    let error = result.unwrap_err();
    assert_eq!(
        error,
        AppError::UnmappedProject {
            project: "web-backend".to_string(),
        }
    );
    assert_eq!(error.to_string(), "No repo folder mapped for project web-backend");
    assert_eq!(setup.state_file_text(), state_before);
    assert_eq!(setup.launch_count(), 0);
    assert!(setup.prompt_files().is_empty());
}

#[test]
fn unmapped_project_can_still_be_snoozed_or_ignored() {
    let mut setup = Setup::new("watcher-unmapped-later").with_pending_issue_two();
    let mut settings = setup.watcher.settings().clone();
    settings.projects.clear();
    setup.watcher.update_settings(settings);

    setup
        .watcher
        .apply_action("2", Action::Ignore, None, None, 1_000)
        .unwrap();

    assert_eq!(setup.state().issues["2"].status, IssueStatus::Ignored);
}

#[test]
fn failed_launch_leaves_the_issue_pending() {
    let launcher = FakeLauncher {
        fail_with: Some(AppError::NoTerminal),
        ..FakeLauncher::default()
    };
    let mut setup =
        Setup::with_fakes("watcher-launch-fails", FakeNotifier::default(), launcher).with_pending_issue_two();
    let state_before = setup.state_file_text();

    let result = setup.watcher.apply_action("2", Action::Fix, None, None, 1_000);

    assert_eq!(result, Err(AppError::NoTerminal));
    assert_eq!(setup.state_file_text(), state_before);
    assert_eq!(setup.state().issues["2"].status, IssueStatus::Pending);
}

#[test]
fn unknown_issue_is_an_error_for_every_action() {
    let mut setup = Setup::new("watcher-unknown").with_pending_issue_two();

    for action in Action::all() {
        let result = setup.watcher.apply_action("99", action, None, None, 1_000);

        assert_eq!(
            result,
            Err(AppError::UnknownIssue {
                issue_id: "99".to_string(),
            }),
            "{action:?}"
        );
    }
    assert_eq!(setup.launch_count(), 0);
}

#[test]
fn prompt_uses_the_latest_fetched_issue_details() {
    let setup = Setup::new("watcher-latest").with_pending_issue_two();

    let preview = setup.watcher.prompt_preview("2", Action::VerifyReal).unwrap().unwrap();

    assert!(preview.contains("Culprit: app/handlers/example"));
    assert!(preview.contains("Events: 3"));
    assert!(preview.contains(&format!("Repository: {}", setup.repo_dir().display())));
}

#[test]
fn prompt_before_any_fetch_in_this_run_comes_from_the_saved_state() {
    let setup = Setup::new("watcher-restart").with_pending_issue_two();
    let fresh_watcher = Watcher::new(
        setup.data_dir(),
        setup.watcher.settings().clone(),
        WatcherServices {
            issue_source: Arc::new(FakeIssueSource::default()),
            secret_store: Arc::new(FakeSecretStore::default()),
            notifier: Arc::new(FakeNotifier::default()),
            launcher: Arc::new(FakeLauncher::default()),
            desktop_launcher: Arc::new(FakeDesktopLauncher::default()),
            link_opener: Arc::new(FakeLinkOpener::default()),
        },
    );

    let preview = fresh_watcher.prompt_preview("2", Action::VerifyReal).unwrap().unwrap();

    assert!(preview.starts_with("Sentry issue WEB-2: TypeError: example 2\n"));
    assert!(preview.contains("Permalink: https://acme.sentry.example/issues/2/"));
    assert!(!preview.contains("Culprit:"));
}

#[test]
fn prompt_preview_is_none_for_later_and_ignore_and_works_without_a_mapping() {
    let mut setup = Setup::new("watcher-preview").with_pending_issue_two();

    assert_eq!(setup.watcher.prompt_preview("2", Action::Later), Ok(None));
    assert_eq!(setup.watcher.prompt_preview("2", Action::Ignore), Ok(None));

    let mut settings = setup.watcher.settings().clone();
    settings.projects.clear();
    setup.watcher.update_settings(settings);
    let preview = setup.watcher.prompt_preview("2", Action::Fix).unwrap().unwrap();
    assert!(!preview.contains("Repository:"));
    assert_eq!(
        setup.watcher.prompt_preview("99", Action::Fix),
        Err(AppError::UnknownIssue {
            issue_id: "99".to_string(),
        })
    );
}

#[test]
fn pending_issues_lists_only_pending_ones_with_their_ids_oldest_first() {
    let mut setup = Setup::new("watcher-pending-list").with_pending_issue_two();
    setup
        .watcher
        .apply_poll(Ok(vec![sample_issue("1"), sample_issue("2"), sample_issue("3")]), 300);
    setup
        .watcher
        .apply_action("2", Action::Ignore, None, None, 400)
        .unwrap();

    let pending_ids: Vec<String> = setup
        .watcher
        .pending_issues()
        .unwrap()
        .into_iter()
        .map(|(issue_id, record)| {
            assert_eq!(record.short_id, format!("WEB-{issue_id}"));
            issue_id
        })
        .collect();

    assert_eq!(pending_ids, vec!["3".to_string()]);
}

#[test]
fn pending_issues_is_empty_before_the_first_poll() {
    let setup = Setup::new("watcher-pending-empty");

    assert_eq!(setup.watcher.pending_issues(), Ok(Vec::new()));
}

#[test]
fn claude_desktop_gets_the_prompt_and_the_repo_and_the_issue_is_opened() {
    for action in Action::all().into_iter().filter(|action| action.is_launch()) {
        let mut setup = Setup::new("watcher-desktop").with_pending_issue_two();

        setup
            .watcher
            .apply_action_in("2", action, OpenClaudeIn::ClaudeDesktop, None, None, 1_000)
            .unwrap();

        let desktop_launches = setup.desktop_launches();
        assert_eq!(desktop_launches.len(), 1, "{action:?}");
        let (repo_path, prompt) = &desktop_launches[0];
        assert_eq!(repo_path, &setup.repo_dir());
        assert!(prompt.starts_with("Sentry issue WEB-2"));
        assert!(prompt.contains(action_instructions(action).unwrap()), "{action:?}");
        assert_eq!(setup.launch_count(), 0);
        assert!(setup.prompt_files().is_empty());
        assert_eq!(setup.state().issues["2"].status, IssueStatus::Opened);
    }
}

#[test]
fn terminal_in_apply_action_in_works_like_apply_action() {
    let mut setup = Setup::new("watcher-terminal-in").with_pending_issue_two();

    setup
        .watcher
        .apply_action_in("2", Action::Fix, OpenClaudeIn::Terminal, None, None, 1_000)
        .unwrap();

    assert_eq!(setup.launch_count(), 1);
    assert!(setup.desktop_launches().is_empty());
    assert_eq!(
        setup.prompt_files(),
        vec![setup.data_dir().join("prompts").join("WEB-2-1000.md")]
    );
    assert_eq!(setup.state().issues["2"].status, IssueStatus::Opened);
}

#[test]
fn claude_desktop_gets_the_edited_prompt_with_the_note() {
    let mut setup = Setup::new("watcher-desktop-edited").with_pending_issue_two();

    setup
        .watcher
        .apply_action_in(
            "2",
            Action::Fix,
            OpenClaudeIn::ClaudeDesktop,
            Some("My own words."),
            Some("Be brief."),
            1_000,
        )
        .unwrap();

    assert_eq!(
        setup.desktop_launches(),
        vec![(
            setup.repo_dir(),
            "My own words.\n\nNote from me:\nBe brief.".to_string()
        )]
    );
}

#[test]
fn failed_claude_desktop_launch_leaves_the_issue_pending() {
    let desktop_launcher = FakeDesktopLauncher {
        fail_with: Some(AppError::LaunchFailed {
            program: "open".to_string(),
            message: "broken".to_string(),
        }),
        ..FakeDesktopLauncher::default()
    };
    let mut setup = Setup::with_desktop_launcher("watcher-desktop-fails", desktop_launcher).with_pending_issue_two();
    let state_before = setup.state_file_text();

    let result = setup
        .watcher
        .apply_action_in("2", Action::Fix, OpenClaudeIn::ClaudeDesktop, None, None, 1_000);

    assert!(matches!(result, Err(AppError::LaunchFailed { .. })));
    assert_eq!(setup.state_file_text(), state_before);
    assert_eq!(setup.state().issues["2"].status, IssueStatus::Pending);
}

#[test]
fn later_and_ignore_open_nothing_whatever_the_target() {
    let mut setup = Setup::new("watcher-desktop-later").with_pending_issue_two();

    setup
        .watcher
        .apply_action_in("2", Action::Later, OpenClaudeIn::ClaudeDesktop, None, None, 1_000)
        .unwrap();

    assert_eq!(setup.state().issues["2"].status, IssueStatus::Snoozed);
    assert!(setup.desktop_launches().is_empty());
    assert_eq!(setup.launch_count(), 0);
}

#[test]
fn assigned_issues_lists_every_status_newest_first() {
    let mut setup = Setup::new("watcher-assigned-list").with_pending_issue_two();
    setup
        .watcher
        .apply_poll(Ok(vec![sample_issue("1"), sample_issue("2"), sample_issue("3")]), 300);
    setup
        .watcher
        .apply_action("3", Action::Ignore, None, None, 400)
        .unwrap();

    let assigned: Vec<(String, IssueStatus)> = setup
        .watcher
        .assigned_issues()
        .unwrap()
        .into_iter()
        .map(|(issue_id, record)| {
            assert_eq!(record.short_id, format!("WEB-{issue_id}"));
            (issue_id, record.status)
        })
        .collect();

    assert_eq!(
        assigned,
        vec![
            ("3".to_string(), IssueStatus::Ignored),
            ("2".to_string(), IssueStatus::Pending),
            ("1".to_string(), IssueStatus::Seen),
        ]
    );
}

#[test]
fn an_issue_recorded_on_the_first_check_can_be_opened_from_mine() {
    let mut setup = Setup::new("watcher-assigned-open");
    setup.watcher.apply_poll(Ok(vec![sample_issue("1")]), 100);
    assert_eq!(setup.watcher.pending_issues(), Ok(Vec::new()));

    setup
        .watcher
        .apply_action_in(
            "1",
            Action::InvestigatePlan,
            OpenClaudeIn::ClaudeDesktop,
            None,
            None,
            200,
        )
        .unwrap();

    assert_eq!(setup.desktop_launches().len(), 1);
    assert_eq!(setup.state().issues["1"].status, IssueStatus::Opened);
}

#[test]
fn assigned_issues_is_empty_before_the_first_poll() {
    let setup = Setup::new("watcher-assigned-empty");

    assert_eq!(setup.watcher.assigned_issues(), Ok(Vec::new()));
}

/// The built-ins plus the README's sample user template, `custom-1`.
fn templates_with_link_template() -> Templates {
    let mut templates = Templates::default();
    let template_id = templates.add("Sentry link");
    templates
        .update(
            &template_id,
            "Sentry link",
            "{link}\n\nCheck this Sentry issue with the Sentry MCP.",
            true,
        )
        .unwrap();
    templates
}

#[test]
fn a_user_template_opens_the_terminal_with_its_prompt_and_marks_opened() {
    let mut setup = Setup::new("watcher-user-template").with_pending_issue_two();
    setup.watcher.update_templates(templates_with_link_template());

    setup
        .watcher
        .apply_template_in("2", "custom-1", OpenClaudeIn::Terminal, None, Some("Be brief."), 1_000)
        .unwrap();

    let prompt_file = setup.data_dir().join("prompts").join("WEB-2-1000.md");
    let prompt = fs::read_to_string(&prompt_file).unwrap();
    assert!(prompt.starts_with("Safety:\n"));
    assert!(prompt.ends_with(
        "https://acme.sentry.example/issues/2/\n\nCheck this Sentry issue with the Sentry MCP.\n\nNote from me:\nBe brief."
    ));
    assert_eq!(setup.launch_count(), 1);
    assert_eq!(setup.state().issues["2"].status, IssueStatus::Opened);
}

#[test]
fn a_user_template_opens_claude_desktop_with_its_prompt() {
    let mut setup = Setup::new("watcher-user-template-desktop").with_pending_issue_two();
    setup.watcher.update_templates(templates_with_link_template());

    setup
        .watcher
        .apply_template_in("2", "custom-1", OpenClaudeIn::ClaudeDesktop, None, None, 1_000)
        .unwrap();

    let desktop_launches = setup.desktop_launches();
    assert_eq!(desktop_launches.len(), 1);
    assert!(desktop_launches[0].1.contains("https://acme.sentry.example/issues/2/"));
    assert!(desktop_launches[0].1.contains("Safety:"));
    assert_eq!(setup.state().issues["2"].status, IssueStatus::Opened);
}

#[test]
fn template_preview_fills_a_user_template_and_keeps_the_note_placeholder() {
    let mut setup = Setup::new("watcher-template-preview").with_pending_issue_two();
    let mut templates = Templates::default();
    let template_id = templates.add("Link");
    templates
        .update(&template_id, "Link", "{short_id} in {repo}: {note}", false)
        .unwrap();
    setup.watcher.update_templates(templates);

    let preview = setup.watcher.template_preview("2", &template_id, None).unwrap();

    assert_eq!(preview, format!("WEB-2 in {}: {{note}}", setup.repo_dir().display()));
}

#[test]
fn an_edited_built_in_is_used_by_its_action() {
    let mut setup = Setup::new("watcher-edited-built-in").with_pending_issue_two();
    let mut templates = Templates::default();
    templates
        .update("fix", "Fix it", "{short_id}: fix it my way.", false)
        .unwrap();
    setup.watcher.update_templates(templates);

    assert_eq!(
        setup.watcher.prompt_preview("2", Action::Fix),
        Ok(Some("WEB-2: fix it my way.".to_string()))
    );
    setup.watcher.apply_action("2", Action::Fix, None, None, 1_000).unwrap();
    let prompt = fs::read_to_string(setup.data_dir().join("prompts").join("WEB-2-1000.md")).unwrap();
    assert_eq!(prompt, "WEB-2: fix it my way.");
}

#[test]
fn an_unknown_template_is_an_error_and_changes_nothing() {
    let mut setup = Setup::new("watcher-unknown-template").with_pending_issue_two();
    let state_before = setup.state_file_text();

    let result = setup
        .watcher
        .apply_template_in("2", "custom-9", OpenClaudeIn::Terminal, None, None, 1_000);

    assert_eq!(
        result,
        Err(AppError::UnknownTemplate {
            template_id: "custom-9".to_string()
        })
    );
    assert_eq!(
        setup.watcher.template_preview("2", "custom-9", None),
        Err(AppError::UnknownTemplate {
            template_id: "custom-9".to_string()
        })
    );
    assert_eq!(setup.state_file_text(), state_before);
    assert_eq!(setup.launch_count(), 0);
}

#[test]
fn opening_someone_elses_issue_is_remembered_but_never_counted_or_notified() {
    let mut setup = Setup::new("watcher-open-elsewhere").with_pending_issue_two();
    let mut others_issue = sample_issue("50");
    others_issue.title = "TypeError: not mine".to_string();
    others_issue.assignee = Some(sample_person("Robin Vale"));

    setup
        .watcher
        .open_sentry_issue(&others_issue, "fix", OpenClaudeIn::Terminal, None, None, 300)
        .unwrap();

    assert_eq!(setup.launch_count(), 1);
    let listed = setup.watcher.sentry_issues(&[others_issue]).unwrap();
    assert_eq!(listed[0].status, Some(IssueStatus::Opened));
    assert!(!listed[0].can_change_status());
    let state_text = setup.state_file_text();
    assert!(state_text.contains("\"50\""), "{state_text}");
    assert!(!state_text.contains("Robin"), "{state_text}");
    assert!(!state_text.contains("robin"), "{state_text}");
    assert!(!state_text.contains("not mine"), "{state_text}");

    let outcome = setup
        .watcher
        .apply_poll(Ok(vec![sample_issue("1"), sample_issue("2")]), 400);
    assert_eq!(outcome.pending_count, 1);
    assert_eq!(setup.notified_batches(), vec![vec!["2".to_string()]]);
    assert!(!setup.state().issues.contains_key("50"));
    assert!(setup.state().opened_elsewhere.contains("50"));
}

#[test]
fn an_opened_issue_that_is_later_assigned_to_the_user_still_notifies() {
    let mut setup = Setup::new("watcher-open-then-assigned");
    setup.watcher.apply_poll(Ok(Vec::new()), 100);
    setup
        .watcher
        .open_sentry_issue(&sample_issue("50"), "fix", OpenClaudeIn::ClaudeDesktop, None, None, 200)
        .unwrap();

    let outcome = setup.watcher.apply_poll(Ok(vec![sample_issue("50")]), 300);

    assert_eq!(outcome.pending_count, 1);
    assert_eq!(setup.notified_batches(), vec![vec!["50".to_string()]]);
    let listed = setup.watcher.sentry_issues(&[sample_issue("50")]).unwrap();
    assert_eq!(listed[0].status, Some(IssueStatus::Pending));
    assert!(listed[0].can_change_status());
}

#[test]
fn opening_ones_own_issue_from_a_sentry_view_marks_its_record() {
    let setup = Setup::new("watcher-open-own").with_pending_issue_two();

    setup
        .watcher
        .open_sentry_issue(&sample_issue("2"), "fix", OpenClaudeIn::Terminal, None, None, 300)
        .unwrap();

    assert_eq!(setup.state().issues["2"].status, IssueStatus::Opened);
    assert!(setup.state().opened_elsewhere.is_empty());
}

#[test]
fn a_sentry_issue_that_cannot_be_opened_is_not_remembered() {
    let setup = Setup::new("watcher-open-unmapped");
    let mut unmapped_issue = sample_issue("50");
    unmapped_issue.project = "billing".to_string();

    let result = setup
        .watcher
        .open_sentry_issue(&unmapped_issue, "fix", OpenClaudeIn::Terminal, None, None, 300);

    assert!(matches!(result, Err(AppError::UnmappedProject { .. })));
    assert_eq!(setup.launch_count(), 0);
    assert!(setup.state().opened_elsewhere.is_empty());
}

#[test]
fn a_page_for_the_window_needs_a_token_and_changes_no_state() {
    let setup = Setup::new("watcher-page").with_pending_issue_two();
    let state_before = setup.state_file_text();
    let issue_source = FakeIssueSource {
        issues: vec![sample_issue("50"), sample_issue("51")],
        fail_with: None,
        ..FakeIssueSource::default()
    };
    let secret_store = FakeSecretStore::default();
    let listing = IssueListing {
        scope: ListingScope::Everyone,
        filters: IssueFilters::default(),
        sort: IssueSort::ViewOrder,
        known_projects: Vec::new(),
    };
    let fetch = || fetch_issue_page(&issue_source, &secret_store, setup.watcher.settings(), &listing, None);

    assert_eq!(fetch(), Err(AppError::NotSetUp));
    *secret_store.token.lock().unwrap() = Some("test-token".to_string());
    assert_eq!(fetch().unwrap().issues.len(), 2);

    assert_eq!(setup.state_file_text(), state_before);
    assert_eq!(setup.notified_batches().len(), 1);
}

#[test]
fn all_own_matches_are_read_page_by_page() {
    let setup = Setup::new("watcher-matches").with_pending_issue_two();
    let issue_source = FakeIssueSource {
        issues: (1..=250).map(|number| sample_issue(&number.to_string())).collect(),
        ..FakeIssueSource::default()
    };
    let secret_store = FakeSecretStore {
        token: Mutex::new(Some("test-token".to_string())),
    };
    let listing = IssueListing {
        scope: ListingScope::OwnMatches,
        filters: IssueFilters::default(),
        sort: IssueSort::ViewOrder,
        known_projects: Vec::new(),
    };

    let matches = fetch_own_matches(&issue_source, &secret_store, setup.watcher.settings(), &listing).unwrap();

    assert_eq!(matches.issues.len(), 250);
    assert_eq!(matches.next_cursor, None);
}

#[test]
fn a_refresh_updates_the_users_own_issue_and_nothing_else() {
    let mut setup = Setup::new("watcher-refresh").with_pending_issue_two();
    let before = setup.state();
    let batches_before = setup.notified_batches();
    let mut refreshed = sample_issue("2");
    refreshed.title = "New title".to_string();
    refreshed.count = Some(99);
    refreshed.priority = Some(Priority::High);
    refreshed.sentry_status = Some(SentryStatus::Resolved);

    assert_eq!(setup.watcher.apply_refresh(&refreshed), Ok(true));

    let after = setup.state();
    let record = &after.issues["2"];
    assert_eq!(record.title, "New title");
    assert_eq!(record.event_count, Some(99));
    assert_eq!(record.priority, Some(Priority::High));
    assert_eq!(record.sentry_status, Some(SentryStatus::Resolved));
    assert_eq!(record.status, before.issues["2"].status);
    assert_eq!(record.first_seen_by_app, before.issues["2"].first_seen_by_app);
    assert_eq!(after.issues.len(), before.issues.len());
    assert_eq!(setup.notified_batches(), batches_before);
    let preview = setup.watcher.prompt_preview("2", Action::Fix).unwrap().unwrap();
    assert!(
        preview.contains("New title") && preview.contains("Events: 99"),
        "{preview}"
    );
}

#[test]
fn a_refresh_of_someone_elses_issue_saves_nothing() {
    let mut setup = Setup::new("watcher-refresh-other").with_pending_issue_two();
    let saved_before = setup.state_file_text();
    let mut issue = sample_issue("50");
    issue.assignee = Some(sample_person("Robin Vale"));

    assert_eq!(setup.watcher.apply_refresh(&issue), Ok(false));

    assert_eq!(setup.state_file_text(), saved_before);
}
