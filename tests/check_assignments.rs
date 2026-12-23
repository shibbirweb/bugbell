use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::config::settings::Settings;
use app::jobs::check_assignments::{PollCommand, poll_interval, start_polling};
use app::models::issue::Issue;
use app::support::errors::AppError;
use app::testing::{FakeIssueSource, FakeSecretStore, sample_issue};

type FetchResult = Result<Vec<Issue>, AppError>;

struct PollSetup {
    commands: Sender<PollCommand>,
    reports: Receiver<FetchResult>,
}

impl PollSetup {
    fn start(settings: Settings, token: Option<&str>) -> PollSetup {
        let issue_source = Arc::new(FakeIssueSource {
            issues: vec![sample_issue("1")],
            ..FakeIssueSource::default()
        });
        let secret_store = Arc::new(FakeSecretStore {
            token: Mutex::new(token.map(str::to_string)),
        });
        let (report_sender, reports) = mpsc::channel();
        let report_sender = Mutex::new(report_sender);
        let commands = start_polling(issue_source, secret_store, settings, move |fetch_result| {
            let _ = report_sender.lock().unwrap().send(fetch_result);
        });
        PollSetup { commands, reports }
    }

    fn next_report(&self) -> FetchResult {
        self.reports
            .recv_timeout(Duration::from_secs(5))
            .expect("a poll report")
    }

    fn has_no_report(&self) -> bool {
        self.reports.recv_timeout(Duration::from_millis(300)).is_err()
    }
}

fn acme_settings() -> Settings {
    Settings {
        org_slug: "acme".to_string(),
        ..Settings::default()
    }
}

#[test]
fn it_fetches_at_once_and_on_check_now() {
    let setup = PollSetup::start(acme_settings(), Some("test-token"));

    assert_eq!(setup.next_report(), Ok(vec![sample_issue("1")]));
    assert!(setup.has_no_report());

    setup.commands.send(PollCommand::CheckNow).unwrap();
    assert_eq!(setup.next_report(), Ok(vec![sample_issue("1")]));
}

#[test]
fn paused_it_fetches_nothing_until_resumed() {
    let setup = PollSetup::start(acme_settings(), Some("test-token"));
    setup.next_report().unwrap();

    setup.commands.send(PollCommand::Pause).unwrap();
    setup.commands.send(PollCommand::CheckNow).unwrap();
    setup
        .commands
        .send(PollCommand::SettingsChanged(Box::new(acme_settings())))
        .unwrap();
    assert!(setup.has_no_report());

    setup.commands.send(PollCommand::Resume).unwrap();
    assert_eq!(setup.next_report(), Ok(vec![sample_issue("1")]));
}

#[test]
fn resume_while_running_does_not_fetch_again() {
    let setup = PollSetup::start(acme_settings(), Some("test-token"));
    setup.next_report().unwrap();

    setup.commands.send(PollCommand::Resume).unwrap();

    assert!(setup.has_no_report());
}

#[test]
fn without_a_token_or_org_slug_it_reports_not_set_up() {
    let setup = PollSetup::start(acme_settings(), None);
    assert_eq!(setup.next_report(), Err(AppError::NotSetUp));

    let setup = PollSetup::start(Settings::default(), Some("test-token"));
    assert_eq!(setup.next_report(), Err(AppError::NotSetUp));
}

#[test]
fn new_settings_are_used_at_once() {
    let setup = PollSetup::start(Settings::default(), Some("test-token"));
    assert_eq!(setup.next_report(), Err(AppError::NotSetUp));

    setup
        .commands
        .send(PollCommand::SettingsChanged(Box::new(acme_settings())))
        .unwrap();

    assert_eq!(setup.next_report(), Ok(vec![sample_issue("1")]));
}

#[test]
fn quit_stops_the_thread() {
    let setup = PollSetup::start(acme_settings(), Some("test-token"));
    setup.next_report().unwrap();

    setup.commands.send(PollCommand::Quit).unwrap();

    assert_eq!(
        setup.reports.recv_timeout(Duration::from_secs(5)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}

#[test]
fn the_interval_follows_poll_minutes_and_is_at_least_a_minute() {
    let five_minutes = Settings {
        poll_minutes: 5,
        ..Settings::default()
    };
    let zero_minutes = Settings {
        poll_minutes: 0,
        ..Settings::default()
    };

    assert_eq!(poll_interval(&five_minutes), Duration::from_secs(300));
    assert_eq!(poll_interval(&zero_minutes), Duration::from_secs(60));
}
