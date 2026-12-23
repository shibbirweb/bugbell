use app::actions::filter_issues::IssueView;
use app::actions::sort_issues::{IssueSort, sort_issues};
use app::models::issue::{IssueRecord, IssueStatus, Priority};
use app::testing::sample_record;

/// Issue 3 has no values yet, as saved by an older version.
fn issues() -> Vec<(String, IssueRecord)> {
    let values = [
        (
            "1",
            Priority::Low,
            10,
            5,
            "2026-01-03T00:00:00Z",
            "2026-01-04T00:00:00Z",
        ),
        (
            "2",
            Priority::High,
            5,
            9,
            "2026-01-01T00:00:00Z",
            "2026-01-06T00:00:00Z",
        ),
        (
            "4",
            Priority::Medium,
            99,
            1,
            "2026-01-02T00:00:00Z",
            "2026-01-05T00:00:00Z",
        ),
    ];
    let mut issues: Vec<(String, IssueRecord)> = values
        .into_iter()
        .map(|(issue_id, priority, events, users, first_seen, last_seen)| {
            let mut record = sample_record(issue_id, IssueStatus::Pending, 100);
            record.priority = Some(priority);
            record.event_count = Some(events);
            record.user_count = Some(users);
            record.first_seen = Some(first_seen.to_string());
            record.last_seen = Some(last_seen.to_string());
            (issue_id.to_string(), record)
        })
        .collect();
    issues.insert(2, ("3".to_string(), sample_record("3", IssueStatus::Pending, 100)));
    issues
}

#[test]
fn each_order_puts_the_most_first_and_missing_values_last() {
    let orders = [
        (IssueSort::ViewOrder, ["1", "2", "3", "4"]),
        (IssueSort::LastSeen, ["2", "4", "1", "3"]),
        (IssueSort::FirstSeen, ["1", "4", "2", "3"]),
        (IssueSort::MostEvents, ["4", "1", "2", "3"]),
        (IssueSort::MostUsers, ["2", "1", "4", "3"]),
        (IssueSort::Priority, ["2", "4", "1", "3"]),
    ];
    for (sort, expected_ids) in orders {
        let mut issues = issues();
        sort_issues(&mut issues, sort);
        let issue_ids: Vec<&str> = issues.iter().map(|(issue_id, _)| issue_id.as_str()).collect();
        assert_eq!(issue_ids, expected_ids, "{sort:?}");
    }
}

#[test]
fn views_read_from_sentry_offer_only_the_orders_sentry_has() {
    let labels = |view| -> Vec<&str> {
        IssueSort::offered_in(view)
            .into_iter()
            .map(|sort| sort.label(view))
            .collect()
    };
    for view in [IssueView::Everyone, IssueView::Resolved] {
        assert_eq!(labels(view), ["Last seen", "First seen", "Most events", "Most users"]);
        assert_eq!(IssueSort::Priority.or_offered_in(view), IssueSort::ViewOrder);
    }
    let own_labels = ["Last seen", "First seen", "Most events", "Most users", "Priority"];
    assert_eq!(labels(IssueView::New)[0], "Longest waiting");
    assert_eq!(labels(IssueView::New)[1..], own_labels);
    assert_eq!(labels(IssueView::Mine)[0], "Newest assigned");
    assert_eq!(labels(IssueView::Mine)[1..], own_labels);
}
