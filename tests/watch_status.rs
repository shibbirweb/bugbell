use app::actions::watch_status::WatchStatus;
use app::services::watcher::PollOutcome;

#[test]
fn before_the_first_poll_it_is_checking() {
    let watch_status = WatchStatus::default();

    assert_eq!(watch_status.status_line(), "Checking Sentry...");
    assert_eq!(watch_status.tray_title(), None);
}

#[test]
fn after_a_poll_it_shows_the_pending_count() {
    let mut watch_status = WatchStatus::default();

    watch_status.record_poll(PollOutcome {
        pending_count: 2,
        last_error: None,
    });

    assert_eq!(watch_status.status_line(), "Watching, 2 new");
    assert_eq!(watch_status.tray_title(), Some("2".to_string()));
    assert_eq!(watch_status.tooltip(), "Bugbell: Watching, 2 new");

    watch_status.record_poll(PollOutcome {
        pending_count: 0,
        last_error: None,
    });
    assert_eq!(watch_status.status_line(), "Watching, nothing new");
    assert_eq!(watch_status.tray_title(), None);
}

#[test]
fn an_error_replaces_the_status_and_long_errors_are_cut_in_the_menu_only() {
    let long_error = "cannot reach Sentry: connection refused while talking to the server at the far end".to_string();
    let mut watch_status = WatchStatus::default();

    watch_status.record_poll(PollOutcome {
        pending_count: 1,
        last_error: Some(long_error.clone()),
    });

    let status_line = watch_status.status_line();
    assert!(status_line.chars().count() <= 60);
    assert!(status_line.starts_with("cannot reach Sentry"));
    assert!(status_line.ends_with("..."));
    assert_eq!(watch_status.tooltip(), format!("Bugbell: {long_error}"));
    assert_eq!(watch_status.tray_title(), Some("1".to_string()));
}

#[test]
fn not_set_up_asks_for_settings() {
    let mut watch_status = WatchStatus::default();

    watch_status.record_poll(PollOutcome {
        pending_count: 0,
        last_error: Some(app::support::errors::AppError::NotSetUp.to_string()),
    });

    assert!(watch_status.status_line().starts_with("Set up in Settings"));
}

#[test]
fn paused_wins_over_errors_and_keeps_the_count() {
    let mut watch_status = WatchStatus::default();
    watch_status.record_poll(PollOutcome {
        pending_count: 3,
        last_error: Some("cannot reach Sentry".to_string()),
    });

    watch_status.is_paused = true;

    assert_eq!(watch_status.status_line(), "Paused");
    assert_eq!(watch_status.tooltip(), "Bugbell: Paused");
    assert_eq!(watch_status.tray_title(), Some("3".to_string()));
}

#[test]
fn review_issues_shows_the_new_count_only_when_issues_wait() {
    let mut watch_status = WatchStatus::default();
    assert_eq!(watch_status.review_label(), "Review issues");

    watch_status.pending_count = 3;
    assert_eq!(watch_status.review_label(), "Review issues (3 new)");
}

#[test]
fn quiet_hours_say_until_when_but_an_error_and_a_pause_come_first() {
    let mut watch_status = WatchStatus {
        quiet_until: Some("09:00".to_string()),
        ..WatchStatus::default()
    };
    assert_eq!(watch_status.status_line(), "Checking Sentry...");

    watch_status.record_poll(PollOutcome {
        pending_count: 2,
        last_error: None,
    });
    assert_eq!(watch_status.status_line(), "Quiet until 09:00");
    assert_eq!(watch_status.tooltip(), "Bugbell: Quiet until 09:00");
    assert_eq!(watch_status.review_label(), "Review issues (2 new)");
    assert_eq!(watch_status.tray_title(), Some("2".to_string()));

    watch_status.last_error = Some("cannot reach Sentry".to_string());
    assert_eq!(watch_status.status_line(), "cannot reach Sentry");
    watch_status.is_paused = true;
    assert_eq!(watch_status.status_line(), "Paused");
}
