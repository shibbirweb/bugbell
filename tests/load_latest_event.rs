use app::actions::build_prompt::preview_event;
use app::actions::load_latest_event::LatestEvents;
use app::support::errors::AppError;

#[test]
fn an_event_is_asked_for_once_and_a_failure_may_be_tried_again() {
    let mut events = LatestEvents::default();
    assert!(events.start_loading("1"));
    assert!(events.is_loading("1"));
    assert!(!events.start_loading("1"));
    assert!(!events.start_loading_again("1"));
    assert!(!events.is_loading("2"));

    let error = events.receive("1", Err(AppError::SentryNoEvent));
    assert_eq!(error, Some(AppError::SentryNoEvent));
    assert_eq!(events.event("1"), None);

    assert!(events.start_loading("1"));
    assert_eq!(events.receive("1", Ok(preview_event())), None);
    assert_eq!(events.event("1"), Some(&preview_event()));
    assert!(!events.start_loading("1"));
}

#[test]
fn a_failed_refresh_keeps_the_event_from_before() {
    let mut events = LatestEvents::default();
    events.start_loading("1");
    events.receive("1", Ok(preview_event()));

    assert!(events.start_loading_again("1"));
    assert_eq!(events.event("1"), Some(&preview_event()));
    events.receive("1", Err(AppError::SentryTokenRejected));
    assert_eq!(events.event("1"), Some(&preview_event()));
}
