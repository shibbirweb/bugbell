use std::sync::Arc;

use app::actions::quiet_hours::quiet_until;
use app::config::quiet_hours::{QuietHours, TimeOfDay};
use app::config::settings::Settings;
use app::models::issue::{AppState, Issue, IssueStatus, Priority, Substatus};
use app::services::watcher::{Watcher, WatcherServices};
use app::support::action::Action;
use app::testing::{
    FakeDesktopLauncher, FakeIssueSource, FakeLauncher, FakeLinkOpener, FakeNotifier, FakeSecretStore, TempDir,
    sample_issue,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;

/// 18 December 2025, 00:00 UTC.
const MIDNIGHT: i64 = 1_766_016_000;

fn quiet_hours(from: &str, to: &str) -> QuietHours {
    QuietHours {
        is_on: true,
        from: TimeOfDay::parse(from).unwrap(),
        to: TimeOfDay::parse(to).unwrap(),
    }
}

/// A moment after `MIDNIGHT`. Hours above 23 are on the next day.
fn at(hour: i64, minute: i64) -> i64 {
    MIDNIGHT + hour * 3_600 + minute * 60
}

fn moment(text: &str) -> i64 {
    text.parse::<Timestamp>().unwrap().as_second()
}

#[test]
fn quiet_hours_last_over_midnight() {
    let quiet_hours = quiet_hours("20:00", "09:00");
    let until = |now: i64| quiet_until(&quiet_hours, now, &TimeZone::UTC);

    assert_eq!(until(at(19, 59)), None);
    assert_eq!(until(at(20, 0)), Some(at(33, 0)));
    assert_eq!(until(at(23, 59)), Some(at(33, 0)));
    assert_eq!(until(at(24, 0)), Some(at(33, 0)));
    assert_eq!(until(at(32, 59)), Some(at(33, 0)));
    assert_eq!(until(at(33, 0)), None);
}

#[test]
fn quiet_hours_within_one_day_and_from_midnight() {
    let lunch = quiet_hours("12:00", "13:30");
    assert_eq!(quiet_until(&lunch, at(11, 59), &TimeZone::UTC), None);
    assert_eq!(quiet_until(&lunch, at(12, 0), &TimeZone::UTC), Some(at(13, 30)));
    assert_eq!(quiet_until(&lunch, at(13, 30), &TimeZone::UTC), None);

    let night = quiet_hours("00:00", "07:00");
    assert_eq!(quiet_until(&night, at(0, 0), &TimeZone::UTC), Some(at(7, 0)));
    assert_eq!(quiet_until(&night, at(23, 59), &TimeZone::UTC), None);
}

#[test]
fn switched_off_or_with_no_length_it_is_never_quiet() {
    let switched_off = QuietHours {
        is_on: false,
        ..quiet_hours("20:00", "09:00")
    };
    let no_length = quiet_hours("20:00", "20:00");
    for hour in 0..24 {
        assert_eq!(quiet_until(&switched_off, at(hour, 0), &TimeZone::UTC), None);
        assert_eq!(quiet_until(&no_length, at(hour, 0), &TimeZone::UTC), None);
    }
}

#[test]
fn quiet_hours_follow_the_local_time() {
    let six_hours_ahead = TimeZone::fixed(jiff::tz::offset(6));
    let quiet_hours = quiet_hours("20:00", "09:00");

    assert_eq!(quiet_until(&quiet_hours, at(13, 59), &six_hours_ahead), None);
    assert_eq!(quiet_until(&quiet_hours, at(14, 0), &six_hours_ahead), Some(at(27, 0)));
}

#[test]
fn when_the_clocks_go_back_quiet_hours_do_not_begin_twice() {
    let time_zone = TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    let until = |to: &str, now: &str| quiet_until(&quiet_hours("20:00", to), moment(now), &time_zone);

    // The hour from 01:00 to 02:00 comes twice on 1 November 2026.
    let first_half_past_one = moment("2026-11-01T01:30:00-04:00");
    assert_eq!(until("01:30", "2026-11-01T01:10:00-04:00"), Some(first_half_past_one));
    assert_eq!(until("01:30", "2026-11-01T01:30:00-04:00"), None);
    assert_eq!(until("01:30", "2026-11-01T01:10:00-05:00"), None);
    assert_eq!(
        until("09:00", "2026-11-01T01:10:00-05:00"),
        Some(moment("2026-11-01T09:00:00-05:00"))
    );
}

#[test]
fn when_the_clocks_go_forward_a_skipped_end_is_an_hour_later() {
    let time_zone = TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    let quiet_hours = quiet_hours("20:00", "02:30");
    let until = |now: &str| quiet_until(&quiet_hours, moment(now), &time_zone);

    // There is no 02:30 on 8 March 2026.
    let end = moment("2026-03-08T03:30:00-04:00");
    assert_eq!(until("2026-03-08T01:59:00-05:00"), Some(end));
    assert_eq!(until("2026-03-08T03:29:00-04:00"), Some(end));
    assert_eq!(until("2026-03-08T03:30:00-04:00"), None);
}

#[test]
fn a_time_of_day_is_read_strictly() {
    for (text, shown) in [
        ("20:00", "20:00"),
        (" 9:05 ", "09:05"),
        ("00:00", "00:00"),
        ("23:59", "23:59"),
    ] {
        assert_eq!(TimeOfDay::parse(text).unwrap().to_string(), shown);
    }
    for text in [
        "", "20", "24:00", "12:60", "12:5", "-1:00", "+1:00", "8 pm", "12:00:00", "123:00", ":30",
    ] {
        assert_eq!(TimeOfDay::parse(text), None, "{text}");
    }
}

struct Setup {
    temp: TempDir,
    notifier: Arc<FakeNotifier>,
    watcher: Watcher,
}

impl Setup {
    /// Quiet from 20:00 to 09:00 UTC, with issue 1 known since a silent first check at noon.
    fn new(label: &str) -> Setup {
        let temp = TempDir::new(label);
        let notifier = Arc::new(FakeNotifier::default());
        let settings = Settings {
            quiet_hours: quiet_hours("20:00", "09:00"),
            ..Settings::default()
        };
        let mut watcher = new_watcher(&temp, settings, notifier.clone());
        watcher.apply_poll(Ok(vec![sample_issue("1")]), at(12, 0));
        Setup {
            temp,
            notifier,
            watcher,
        }
    }

    fn check(&mut self, issue_ids: &[&str], now: i64) -> usize {
        let issues = issue_ids.iter().map(|issue_id| sample_issue(issue_id)).collect();
        self.watcher.apply_poll(Ok(issues), now).pending_count
    }

    fn notified(&self) -> Vec<Vec<String>> {
        let notified = self.notifier.notified.lock().unwrap();
        notified
            .iter()
            .map(|issues| issues.iter().map(|issue| issue.id.clone()).collect())
            .collect()
    }

    fn state(&self) -> AppState {
        AppState::load(self.temp.path()).unwrap()
    }
}

fn new_watcher(temp: &TempDir, settings: Settings, notifier: Arc<FakeNotifier>) -> Watcher {
    let services = WatcherServices {
        issue_source: Arc::new(FakeIssueSource::default()),
        secret_store: Arc::new(FakeSecretStore::default()),
        notifier,
        launcher: Arc::new(FakeLauncher::default()),
        desktop_launcher: Arc::new(FakeDesktopLauncher::default()),
        link_opener: Arc::new(FakeLinkOpener::default()),
    };
    Watcher::new(temp.path().to_path_buf(), settings, services).in_time_zone(TimeZone::UTC)
}

#[test]
fn in_quiet_hours_issues_count_but_are_notified_together_at_the_end() {
    let mut setup = Setup::new("quiet-summary");

    assert_eq!(setup.check(&["1", "2"], at(21, 0)), 1);
    assert_eq!(setup.check(&["1", "2", "3"], at(26, 0)), 2);
    setup.watcher.release_held_issues(at(32, 59)).unwrap();
    assert!(setup.notified().is_empty());
    assert_eq!(setup.state().issues["3"].status, IssueStatus::Pending);

    setup.watcher.release_held_issues(at(33, 0)).unwrap();
    assert_eq!(setup.notified(), [["2", "3"]]);

    setup.watcher.release_held_issues(at(33, 1)).unwrap();
    setup.check(&["1", "2", "3"], at(33, 5));
    assert_eq!(setup.notified().len(), 1);
    assert!(setup.state().held_issues.is_empty());
}

#[test]
fn a_check_after_the_end_puts_the_held_and_its_own_issues_in_one_notification() {
    let mut setup = Setup::new("quiet-one-notification");
    setup.check(&["1", "2"], at(21, 0));

    setup.check(&["1", "2", "3"], at(33, 0));

    assert_eq!(setup.notified(), [["2", "3"]]);
}

#[test]
fn the_summary_leaves_out_what_is_no_longer_new() {
    let mut setup = Setup::new("quiet-no-longer-new");
    setup.check(&["1", "2", "3", "4", "5"], at(21, 0));
    setup
        .watcher
        .apply_action("2", Action::Ignore, None, None, at(22, 0))
        .unwrap();
    setup
        .watcher
        .apply_action("3", Action::Later, None, None, at(32, 59))
        .unwrap();
    setup.check(&["1", "2", "3", "5"], at(23, 0));

    setup.watcher.release_held_issues(at(33, 0)).unwrap();
    assert_eq!(setup.notified(), [["5"]]);

    // The snooze runs out later and is notified as always.
    setup.check(&["1", "2", "3", "5"], at(34, 0));
    assert_eq!(setup.notified(), [["5"], ["3"]]);
}

#[test]
fn nothing_is_notified_at_the_end_when_nothing_is_left() {
    let mut setup = Setup::new("quiet-nothing-left");
    setup.check(&["1", "2"], at(21, 0));
    setup.check(&["1"], at(22, 0));

    setup.watcher.release_held_issues(at(33, 0)).unwrap();

    assert!(setup.notified().is_empty());
    assert!(setup.state().held_issues.is_empty());
}

#[test]
fn a_change_for_the_worse_waits_for_the_end_too_and_says_why() {
    let mut setup = Setup::new("quiet-change");
    let worse_issue = Issue {
        substatus: Some(Substatus::Escalating),
        priority: Some(Priority::High),
        ..sample_issue("1")
    };
    setup.watcher.apply_poll(Ok(vec![worse_issue.clone()]), at(21, 0));
    setup.watcher.apply_poll(Ok(vec![worse_issue]), at(22, 0));
    assert!(setup.notified().is_empty());

    setup.watcher.release_held_issues(at(33, 0)).unwrap();

    let notified = setup.notifier.notified.lock().unwrap();
    assert_eq!(notified.len(), 1);
    assert_eq!(notified[0][0].short_id, "WEB-1");
    assert_eq!(notified[0][0].substatus, Some(Substatus::Escalating));
    assert_eq!(notified[0][0].priority, Some(Priority::High));
}

#[test]
fn held_issues_survive_a_restart_and_a_failed_check() {
    let mut setup = Setup::new("quiet-restart");
    setup.check(&["1", "2"], at(21, 0));
    let settings = setup.watcher.settings().clone();
    setup.watcher = new_watcher(&setup.temp, settings, setup.notifier.clone());

    let offline = app::support::errors::AppError::SentryNetwork {
        message: "offline".to_string(),
    };
    setup.watcher.apply_poll(Err(offline), at(33, 0));
    assert!(setup.notified().is_empty());

    setup.watcher.release_held_issues(at(33, 0)).unwrap();
    assert_eq!(setup.notified(), [["2"]]);
}

#[test]
fn switching_quiet_hours_off_releases_what_was_held() {
    let mut setup = Setup::new("quiet-switched-off");
    setup.check(&["1", "2"], at(21, 0));
    assert_eq!(setup.watcher.quiet_until(at(21, 0)), Some(at(33, 0)));

    setup.watcher.update_settings(Settings::default());

    assert_eq!(setup.watcher.quiet_until(at(21, 0)), None);
    setup.watcher.release_held_issues(at(21, 1)).unwrap();
    assert_eq!(setup.notified(), [["2"]]);
}

#[test]
fn the_first_check_in_quiet_hours_holds_nothing() {
    let temp = TempDir::new("quiet-first-check");
    let notifier = Arc::new(FakeNotifier::default());
    let settings = Settings {
        quiet_hours: quiet_hours("20:00", "09:00"),
        ..Settings::default()
    };
    let mut watcher = new_watcher(&temp, settings, notifier.clone());

    watcher.apply_poll(Ok(vec![sample_issue("1")]), at(21, 0));
    watcher.release_held_issues(at(33, 0)).unwrap();

    assert!(notifier.notified.lock().unwrap().is_empty());
}
