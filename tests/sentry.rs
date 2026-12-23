use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use app::actions::describe_issue::clock_time;
use app::actions::filter_issues::{AssigneeFilter, FilterField, IssueFilters, IssueListing, ListingScope};
use app::actions::sort_issues::IssueSort;
use app::config::settings::{ProjectMapping, Settings};
use app::models::issue::{AssigneeKind, Priority, SentryStatus, Substatus};
use app::services::sentry::{IssuePage, IssueSource, SentryClient};
use app::support::errors::AppError;
use jiff::tz::TimeZone;

#[test]
fn one_page_sends_the_documented_request_and_maps_every_field() {
    let server = MockSentry::start(vec![CannedResponse::json(
        200,
        &[("Link", &link_header("0:0:1", "false", "0:100:0", "false"))],
        FULL_ISSUE_PAGE,
    )]);

    let issues = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect("fetch succeeds");

    let requests = server.finish();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/api/0/organizations/acme/issues/");
    assert_eq!(
        request.query_value("query").as_deref(),
        Some("is:unresolved assigned:me")
    );
    assert_eq!(request.query_value("statsPeriod").as_deref(), Some("90d"));
    assert_eq!(request.query_value("limit").as_deref(), Some("100"));
    assert_eq!(request.query_value("cursor"), None);
    assert_eq!(request.header("authorization").as_deref(), Some("Bearer test-token"));

    assert_eq!(issues.len(), 1);
    let issue = &issues[0];
    assert_eq!(issue.id, "4501");
    assert_eq!(issue.short_id, "WEB-BACKEND-1A");
    assert_eq!(issue.title, "TypeError: cannot read property of undefined");
    assert_eq!(issue.culprit.as_deref(), Some("app/handlers/orders in create"));
    assert_eq!(issue.project, "web-backend");
    assert_eq!(issue.permalink, "https://acme.sentry.example/issues/4501/");
    assert_eq!(issue.level.as_deref(), Some("error"));
    assert_eq!(issue.count, Some(150));
    assert_eq!(issue.user_count, Some(7));
    assert_eq!(issue.first_seen.as_deref(), Some("2026-01-01T10:00:00Z"));
    assert_eq!(issue.last_seen.as_deref(), Some("2026-01-02T11:30:00Z"));
}

#[test]
fn a_trailing_slash_in_the_base_url_is_trimmed() {
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], "[]")]);

    let issues = SentryClient::new()
        .fetch_assigned(&settings_for(&format!("{}/", server.base_url()), "acme"), "test-token")
        .expect("fetch succeeds");

    assert!(issues.is_empty());
    assert_eq!(server.finish()[0].path, "/api/0/organizations/acme/issues/");
}

#[test]
fn the_org_slug_is_url_encoded_in_the_path() {
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], "[]")]);

    SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme team/x"), "test-token")
        .expect("fetch succeeds");

    assert_eq!(server.finish()[0].path, "/api/0/organizations/acme%20team%2Fx/issues/");
}

#[test]
fn two_pages_follow_the_next_link_cursor() {
    let server = MockSentry::start(vec![
        CannedResponse::json(
            200,
            &[("Link", &link_header("0:0:1", "false", "0:100:0", "true"))],
            &issue_page(&["101", "102"]),
        ),
        CannedResponse::json(
            200,
            &[("Link", &link_header("0:0:1", "true", "0:200:0", "false"))],
            &issue_page(&["103"]),
        ),
    ]);

    let issues = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect("fetch succeeds");

    let requests = server.finish();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].query_value("cursor"), None);
    assert_eq!(requests[1].path, "/api/0/organizations/acme/issues/");
    assert_eq!(requests[1].query_value("cursor").as_deref(), Some("0:100:0"));
    assert_eq!(
        requests[1].query_value("query").as_deref(),
        Some("is:unresolved assigned:me")
    );
    assert_eq!(
        requests[1].header("authorization").as_deref(),
        Some("Bearer test-token")
    );
    let issue_ids: Vec<&str> = issues.iter().map(|issue| issue.id.as_str()).collect();
    assert_eq!(issue_ids, vec!["101", "102", "103"]);
}

#[test]
fn paging_stops_after_five_pages() {
    let responses = (1..=6)
        .map(|page_number| {
            CannedResponse::json(
                200,
                &[(
                    "Link",
                    &link_header("0:0:1", "false", &format!("0:{}:0", page_number * 100), "true"),
                )],
                &issue_page(&[&page_number.to_string()]),
            )
        })
        .collect();
    let server = MockSentry::start(responses);

    let issues = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect("fetch succeeds");

    assert_eq!(issues.len(), 5);
    assert_eq!(server.finish().len(), 5);
}

#[test]
fn missing_and_odd_fields_never_fail_the_fetch() {
    let body = r#"[
        {"id": "201"},
        {"id": 202, "shortId": "WEB-BACKEND-2", "title": "Odd types", "count": "not a number", "userCount": 1.5,
         "culprit": 12, "project": "web-backend", "level": null, "unknownField": {"nested": true}},
        {"shortId": "WEB-BACKEND-3", "title": "No id"},
        "not an object",
        {"id": "204", "count": 9, "userCount": "4", "project": {"id": "2", "name": "Web Backend"}}
    ]"#;
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], body)]);

    let issues = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect("fetch succeeds");

    server.finish();
    let issue_ids: Vec<&str> = issues.iter().map(|issue| issue.id.as_str()).collect();
    assert_eq!(issue_ids, vec!["201", "202", "204"]);

    let bare = &issues[0];
    assert_eq!(bare.short_id, "");
    assert_eq!(bare.title, "");
    assert_eq!(bare.project, "");
    assert_eq!(bare.permalink, "");
    assert_eq!(bare.culprit, None);
    assert_eq!(bare.level, None);
    assert_eq!(bare.count, None);
    assert_eq!(bare.user_count, None);
    assert_eq!(bare.first_seen, None);
    assert_eq!(bare.last_seen, None);

    let odd = &issues[1];
    assert_eq!(odd.short_id, "WEB-BACKEND-2");
    assert_eq!(odd.title, "Odd types");
    assert_eq!(odd.count, None);
    assert_eq!(odd.user_count, None);
    assert_eq!(odd.culprit, None);
    assert_eq!(odd.project, "");

    let numbers = &issues[2];
    assert_eq!(numbers.count, Some(9));
    assert_eq!(numbers.user_count, Some(4));
    assert_eq!(numbers.project, "");
}

#[test]
fn http_401_means_the_token_was_rejected_and_never_shows_the_token() {
    let server = MockSentry::start(vec![CannedResponse::json(401, &[], r#"{"detail": "Invalid token"}"#)]);

    let error = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token-secret")
        .expect_err("fetch fails");

    server.finish();
    assert_eq!(error, AppError::SentryTokenRejected);
    assert!(error.to_string().contains("401"));
    assert!(!error.to_string().contains("test-token-secret"));
    assert!(!format!("{error:?}").contains("test-token-secret"));
}

#[test]
fn http_403_means_the_token_lacks_access() {
    let server = MockSentry::start(vec![CannedResponse::json(403, &[], r#"{"detail": "forbidden"}"#)]);

    let error = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect_err("fetch fails");

    server.finish();
    assert_eq!(error, AppError::SentryMissingScope);
    assert!(error.to_string().contains("event:read"));
}

#[test]
fn http_404_means_the_org_slug_is_wrong() {
    let server = MockSentry::start(vec![CannedResponse::json(
        404,
        &[],
        r#"{"detail": "The requested resource does not exist"}"#,
    )]);

    let error = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect_err("fetch fails");

    server.finish();
    assert_eq!(
        error,
        AppError::SentryOrgNotFound {
            org_slug: "acme".to_string(),
        }
    );
    assert!(error.to_string().contains("\"acme\""));
}

#[test]
fn other_http_statuses_are_reported_with_their_code() {
    let server = MockSentry::start(vec![CannedResponse::json(502, &[], "bad gateway")]);

    let error = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect_err("fetch fails");

    server.finish();
    assert_eq!(error, AppError::SentryStatus { status: 502 });
}

#[test]
fn invalid_json_is_a_response_error() {
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], "{not json")]);

    let error = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect_err("fetch fails");

    server.finish();
    assert!(matches!(error, AppError::SentryResponse { .. }), "got {error:?}");
}

#[test]
fn a_json_object_instead_of_a_list_is_a_response_error() {
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], r#"{"detail": "odd"}"#)]);

    let error = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect_err("fetch fails");

    server.finish();
    assert!(matches!(error, AppError::SentryResponse { .. }), "got {error:?}");
}

#[test]
fn an_unreachable_server_is_a_network_error() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let base_url = format!("http://{}", listener.local_addr().expect("address"));
    drop(listener);

    let error = SentryClient::new()
        .fetch_assigned(&settings_for(&base_url, "acme"), "test-token")
        .expect_err("fetch fails");

    assert!(matches!(error, AppError::SentryNetwork { .. }), "got {error:?}");
    assert!(!error.to_string().contains("test-token"));
}

#[test]
fn an_empty_org_slug_fails_before_any_request() {
    let error = SentryClient::new()
        .fetch_assigned(&settings_for("http://127.0.0.1:9", "  "), "test-token")
        .expect_err("fetch fails");

    assert_eq!(error, AppError::MissingOrgSlug);
}

const FULL_ISSUE_PAGE: &str = r#"[
  {
    "annotations": [],
    "assignedTo": {"type": "user", "id": "1", "name": "Jane Doe", "email": "jane@example.com"},
    "count": "150",
    "culprit": "app/handlers/orders in create",
    "firstSeen": "2026-01-01T10:00:00Z",
    "hasSeen": false,
    "id": "4501",
    "isBookmarked": false,
    "lastSeen": "2026-01-02T11:30:00Z",
    "level": "error",
    "metadata": {"title": "TypeError: cannot read property of undefined"},
    "permalink": "https://acme.sentry.example/issues/4501/",
    "project": {"id": "2", "name": "Web Backend", "slug": "web-backend", "platform": "python"},
    "shortId": "WEB-BACKEND-1A",
    "stats": {"24h": [[1767225600, 4], [1767229200, 9]]},
    "status": "unresolved",
    "title": "TypeError: cannot read property of undefined",
    "type": "error",
    "userCount": 7
  }
]"#;

#[test]
fn everyone_asks_for_one_page_of_the_mapped_projects() {
    let server = MockSentry::start(vec![CannedResponse::json(
        200,
        &[("Link", &link_header("0:0:1", "false", "0:25:0", "true"))],
        &issue_page(&["101", "102"]),
    )]);
    let settings = mapped_settings_for(&server.base_url());

    let page = SentryClient::new()
        .fetch_page(&settings, "test-token", &everyone(IssueFilters::default()), None)
        .expect("fetch succeeds");

    let requests = server.finish();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/api/0/organizations/acme/issues/");
    assert_eq!(request.query_value("query").as_deref(), Some("is:unresolved"));
    assert_eq!(request.query_value("statsPeriod").as_deref(), Some("90d"));
    assert_eq!(request.query_value("limit").as_deref(), Some("25"));
    assert_eq!(request.query_value("cursor"), None);
    assert_eq!(request.header("authorization").as_deref(), Some("Bearer test-token"));
    let projects: Vec<&str> = request
        .query
        .iter()
        .filter(|(name, _)| name == "project")
        .map(|(_, value)| value.as_str())
        .collect();
    assert_eq!(projects, ["web-backend", "mobile-api"]);
    assert_eq!(page.issues.len(), 2);
    assert_eq!(page.next_cursor.as_deref(), Some("0:25:0"));
}

#[test]
fn the_next_page_sends_the_cursor_and_the_last_one_has_none() {
    let server = MockSentry::start(vec![CannedResponse::json(
        200,
        &[("Link", &link_header("0:0:1", "true", "0:50:0", "false"))],
        &issue_page(&["103"]),
    )]);

    let page = SentryClient::new()
        .fetch_page(
            &mapped_settings_for(&server.base_url()),
            "test-token",
            &resolved(),
            Some("0:25:0"),
        )
        .expect("fetch succeeds");

    let requests = server.finish();
    assert_eq!(requests[0].method, "GET");
    assert_eq!(
        requests[0].query_value("query").as_deref(),
        Some("is:resolved assigned:me")
    );
    assert_eq!(requests[0].query_value("statsPeriod").as_deref(), Some("90d"));
    assert_eq!(requests[0].query_value("cursor").as_deref(), Some("0:25:0"));
    assert_eq!(requests[0].query_value("project"), None);
    assert_eq!(page.next_cursor, None);
}

#[test]
fn filters_and_sort_are_part_of_every_page_request() {
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], "[]")]);
    let mut filters = IssueFilters {
        assigned_to: vec![AssigneeFilter::Person {
            name: "Robin Vale".to_string(),
            email: "robin.vale@example.com".to_string(),
        }],
        ..IssueFilters::default()
    };
    filters.toggle_value(FilterField::Project, "mobile-api");
    filters.toggle_value(FilterField::Environment, "production");
    filters.toggle_value(FilterField::Environment, "staging & more");
    let listing = IssueListing {
        sort: IssueSort::MostUsers,
        ..everyone(filters)
    };

    SentryClient::new()
        .fetch_page(
            &mapped_settings_for(&server.base_url()),
            "test-token",
            &listing,
            Some("0:25:0"),
        )
        .expect("fetch succeeds");

    let requests = server.finish();
    let request = &requests[0];
    assert_eq!(request.method, "GET");
    assert_eq!(
        request.query_value("query").as_deref(),
        Some(r#"is:unresolved assigned:"robin.vale@example.com""#)
    );
    assert_eq!(request.query_values("project"), ["mobile-api"]);
    assert_eq!(request.query_values("environment"), ["production", "staging & more"]);
    assert_eq!(request.query_value("sort").as_deref(), Some("user"));
    assert_eq!(request.query_value("cursor").as_deref(), Some("0:25:0"));
}

#[test]
fn environments_are_read_with_one_get_request_and_without_the_hidden_ones() {
    let body = r#"[{"id": "1", "name": "production"}, {"id": "2", "name": ""}, {"id": "3"}, 7, {"name": "staging"}]"#;
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], body)]);

    let environments = SentryClient::new().fetch_environments(&settings_for(&server.base_url(), "acme"), "test-token");

    let requests = server.finish();
    assert_eq!(environments, Ok(vec!["production".to_string(), "staging".to_string()]));
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, "GET");
    assert_eq!(requests[0].path, "/api/0/organizations/acme/environments/");
    assert_eq!(requests[0].query_values("visibility"), ["visible"]);
}

#[test]
fn environments_the_token_may_not_read_are_an_error() {
    let server = MockSentry::start(vec![CannedResponse::json(403, &[], "{}")]);

    let environments = SentryClient::new().fetch_environments(&settings_for(&server.base_url(), "acme"), "test-token");

    server.finish();
    assert_eq!(environments, Err(AppError::SentryMissingScope));
}

#[test]
fn a_refused_search_says_what_sentry_says() {
    let answers = [
        (
            r#"{"detail": "Invalid priority value of 'x'"}"#,
            "Invalid priority value of 'x'",
        ),
        ("not json", ""),
    ];
    for (body, reason) in answers {
        let server = MockSentry::start(vec![CannedResponse::json(400, &[], body)]);

        let result = SentryClient::new().fetch_page(
            &mapped_settings_for(&server.base_url()),
            "test-token",
            &resolved(),
            None,
        );

        server.finish();
        let error = AppError::SentryQueryRefused {
            reason: reason.to_string(),
        };
        assert!(error.to_string().contains("HTTP 400") && error.to_string().contains(reason));
        assert_eq!(result, Err(error));
    }
}

#[test]
fn an_unknown_environment_is_not_blamed_on_the_org_slug() {
    let server = MockSentry::start(vec![CannedResponse::json(404, &[], "{}")]);
    let mut filters = IssueFilters::default();
    filters.toggle_value(FilterField::Environment, "no-such-place");

    let result = SentryClient::new().fetch_page(
        &mapped_settings_for(&server.base_url()),
        "test-token",
        &everyone(filters),
        None,
    );

    server.finish();
    assert_eq!(result, Err(AppError::SentryEnvironmentNotFound));
}

#[test]
fn the_rate_limit_says_when_to_try_again() {
    let reset = ("X-Sentry-Rate-Limit-Reset", "1766000000");
    for (headers, resets_at) in [(vec![reset], Some(1_766_000_000)), (Vec::new(), None)] {
        let server = MockSentry::start(vec![CannedResponse::json(429, &headers, "{}")]);

        let result = SentryClient::new().fetch_page(
            &mapped_settings_for(&server.base_url()),
            "test-token",
            &resolved(),
            None,
        );

        server.finish();
        assert_eq!(result, Err(AppError::SentryRateLimited { resets_at }));
    }
    let clock_time = clock_time(1_766_000_059, TimeZone::system());
    let known = AppError::SentryRateLimited {
        resets_at: Some(1_766_000_000),
    };
    assert!(known.to_string().ends_with(&format!("try again at {clock_time}")));
    let unknown = AppError::SentryRateLimited { resets_at: None };
    assert!(unknown.to_string().ends_with("try again in a minute"));
}

#[test]
fn everyone_without_mapped_projects_asks_nothing() {
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], "[]")]);

    let page = SentryClient::new()
        .fetch_page(
            &settings_for(&server.base_url(), "acme"),
            "test-token",
            &everyone(IssueFilters::default()),
            None,
        )
        .expect("nothing to fetch");

    assert_eq!(page, IssuePage::default());
    assert!(server.finish().is_empty());
}

#[test]
fn a_page_reports_the_same_errors_as_a_check() {
    let server = MockSentry::start(vec![CannedResponse::json(401, &[], "{}")]);

    let result = SentryClient::new().fetch_page(
        &mapped_settings_for(&server.base_url()),
        "test-token",
        &resolved(),
        None,
    );

    server.finish();
    assert_eq!(result, Err(AppError::SentryTokenRejected));
}

#[test]
fn status_and_assignee_are_read_and_odd_values_never_drop_an_issue() {
    let body = r##"[
        {"id": "1", "status": "resolved",
         "assignedTo": {"type": "user", "id": "7", "name": "Robin Vale", "email": "robin.vale@example.com"}},
        {"id": "2", "status": "unresolved", "assignedTo": {"type": "team", "id": 9, "name": "platform"}},
        {"id": "3", "status": "ignored", "assignedTo": {"type": "user", "id": "8", "name": "", "email": "cleo@example.com"}},
        {"id": "4", "status": 5, "assignedTo": null},
        {"id": "5", "assignedTo": "user:7"},
        {"id": "6", "assignedTo": {"type": "robot", "name": "Helper"}},
        {"id": "7", "assignedTo": {"type": "user", "id": "10", "name": null, "email": 3}}
    ]"##;
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], body)]);

    let issues = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect("fetch succeeds");

    server.finish();
    assert_eq!(issues.len(), 7);
    let statuses: Vec<Option<SentryStatus>> = issues.iter().take(4).map(|issue| issue.sentry_status).collect();
    assert_eq!(
        statuses,
        [
            Some(SentryStatus::Resolved),
            Some(SentryStatus::Unresolved),
            Some(SentryStatus::Archived),
            None
        ]
    );
    let labels: Vec<Option<String>> = issues
        .iter()
        .map(|issue| issue.assignee.as_ref().map(|assignee| assignee.label()))
        .collect();
    let label = |text: &str| Some(text.to_string());
    assert_eq!(
        labels,
        [
            label("Robin Vale"),
            label("#platform"),
            label("cleo@example.com"),
            None,
            None,
            label("Helper"),
            None,
        ]
    );
    let team = issues[1].assignee.as_ref().expect("a team");
    assert_eq!(team.kind, AssigneeKind::Team);
    assert_eq!(team.id, "9");
}

#[test]
fn priority_is_read_and_a_missing_or_unknown_one_is_left_out() {
    let body = r#"[
        {"id": "1", "priority": "high"},
        {"id": "2", "priority": "medium", "priorityLockedAt": null},
        {"id": "3", "priority": "low"},
        {"id": "4", "priority": "urgent"},
        {"id": "5", "priority": null},
        {"id": "6", "priority": 75},
        {"id": "7"}
    ]"#;
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], body)]);

    let issues = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect("fetch succeeds");

    server.finish();
    let priorities: Vec<Option<Priority>> = issues.iter().map(|issue| issue.priority).collect();
    assert_eq!(
        priorities,
        [
            Some(Priority::High),
            Some(Priority::Medium),
            Some(Priority::Low),
            None,
            None,
            None,
            None,
        ]
    );
}

#[test]
fn substatus_is_read_and_a_missing_or_unknown_one_is_left_out() {
    let body = r#"[
        {"id": "1", "substatus": "new"},
        {"id": "2", "substatus": "ongoing"},
        {"id": "3", "substatus": "escalating"},
        {"id": "4", "substatus": "regressed"},
        {"id": "5", "substatus": "archived_until_escalating"},
        {"id": "6", "substatus": null},
        {"id": "7"}
    ]"#;
    let server = MockSentry::start(vec![CannedResponse::json(200, &[], body)]);

    let issues = SentryClient::new()
        .fetch_assigned(&settings_for(&server.base_url(), "acme"), "test-token")
        .expect("fetch succeeds");

    server.finish();
    let substatuses: Vec<Option<Substatus>> = issues.iter().map(|issue| issue.substatus).collect();
    assert_eq!(
        substatuses,
        [
            Some(Substatus::New),
            Some(Substatus::Ongoing),
            Some(Substatus::Escalating),
            Some(Substatus::Regressed),
            None,
            None,
            None,
        ]
    );
}

#[test]
fn one_issue_and_its_latest_event_are_read_with_get_requests() {
    let server = MockSentry::start(vec![
        CannedResponse::json(
            200,
            &[],
            r#"{"id": "45/01", "shortId": "WEB-1", "priority": "high", "count": "7", "status": "resolved"}"#,
        ),
        CannedResponse::json(200, &[], r#"{"tags": [{"key": "environment", "value": "production"}]}"#),
    ]);
    let settings = settings_for(&server.base_url(), "acme");

    let issue = SentryClient::new()
        .fetch_issue(&settings, "test-token", "45/01")
        .expect("the issue");
    let event = SentryClient::new()
        .fetch_latest_event(&settings, "test-token", "45/01")
        .expect("the event");

    assert_eq!(issue.priority, Some(Priority::High));
    assert_eq!(issue.count, Some(7));
    assert_eq!(issue.sentry_status, Some(SentryStatus::Resolved));
    assert_eq!(event.tag("environment"), Some("production"));
    let requests = server.finish();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].path, "/api/0/organizations/acme/issues/45%2F01/");
    assert_eq!(
        requests[1].path,
        "/api/0/organizations/acme/issues/45%2F01/events/latest/"
    );
    assert_eq!(requests[1].query_value("collapse").as_deref(), Some("adjacentEvents"));
    for request in &requests {
        assert_eq!(request.method, "GET");
        assert_eq!(request.header("authorization").as_deref(), Some("Bearer test-token"));
    }
}

#[test]
fn one_issue_and_its_event_report_what_went_wrong() {
    let client = SentryClient::new();
    for (status, issue_error, event_error) in [
        (401, AppError::SentryTokenRejected, AppError::SentryTokenRejected),
        (403, AppError::SentryMissingScope, AppError::SentryMissingScope),
        (404, AppError::SentryIssueNotFound, AppError::SentryNoEvent),
        (
            500,
            AppError::SentryStatus { status: 500 },
            AppError::SentryStatus { status: 500 },
        ),
    ] {
        let server = MockSentry::start(vec![
            CannedResponse::json(status, &[], "{}"),
            CannedResponse::json(status, &[], "{}"),
        ]);
        let settings = settings_for(&server.base_url(), "acme");
        assert_eq!(client.fetch_issue(&settings, "test-token", "1"), Err(issue_error));
        assert_eq!(
            client.fetch_latest_event(&settings, "test-token", "1"),
            Err(event_error)
        );
        server.finish();
    }

    let unreachable = settings_for("http://127.0.0.1:1", "acme");
    assert!(matches!(
        client.fetch_issue(&unreachable, "test-token", "1"),
        Err(AppError::SentryNetwork { .. })
    ));
    assert!(matches!(
        client.fetch_latest_event(&unreachable, "test-token", "1"),
        Err(AppError::SentryNetwork { .. })
    ));
}

#[test]
fn a_merged_issue_or_one_without_an_id_is_not_taken_over() {
    let server = MockSentry::start(vec![
        CannedResponse::json(200, &[], r#"{"id": "2", "shortId": "WEB-2"}"#),
        CannedResponse::json(200, &[], r#"{"shortId": "WEB-1"}"#),
    ]);
    let settings = settings_for(&server.base_url(), "acme");
    let client = SentryClient::new();

    assert_eq!(
        client.fetch_issue(&settings, "test-token", "1"),
        Err(AppError::SentryIssueMerged {
            short_id: "WEB-2".to_string()
        })
    );
    assert!(matches!(
        client.fetch_issue(&settings, "test-token", "1"),
        Err(AppError::SentryResponse { .. })
    ));
    server.finish();
}

fn everyone(filters: IssueFilters) -> IssueListing {
    IssueListing {
        scope: ListingScope::Everyone,
        filters,
        sort: IssueSort::ViewOrder,
        known_projects: Vec::new(),
    }
}

fn resolved() -> IssueListing {
    IssueListing {
        scope: ListingScope::Resolved,
        ..everyone(IssueFilters::default())
    }
}

fn mapped_settings_for(base_url: &str) -> Settings {
    let mapping = |project: &str| ProjectMapping {
        sentry_project: project.to_string(),
        repo_path: format!("/path/to/{project}").into(),
    };
    Settings {
        issues_per_load: 25,
        projects: vec![mapping("web-backend"), mapping("mobile-api")],
        ..settings_for(base_url, "acme")
    }
}

fn settings_for(base_url: &str, org_slug: &str) -> Settings {
    Settings {
        sentry_base_url: base_url.to_string(),
        org_slug: org_slug.to_string(),
        ..Settings::default()
    }
}

fn issue_page(issue_ids: &[&str]) -> String {
    let items: Vec<String> = issue_ids
        .iter()
        .map(|issue_id| {
            format!(
                r#"{{"id": "{issue_id}", "shortId": "WEB-BACKEND-{issue_id}", "title": "Error {issue_id}", "project": {{"slug": "web-backend"}}}}"#
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn link_header(previous_cursor: &str, previous_results: &str, next_cursor: &str, next_results: &str) -> String {
    format!(
        "<https://acme.sentry.example/api/0/organizations/acme/issues/?&cursor={previous_cursor}>; rel=\"previous\"; \
         results=\"{previous_results}\"; cursor=\"{previous_cursor}\", \
         <https://acme.sentry.example/api/0/organizations/acme/issues/?&cursor={next_cursor}>; rel=\"next\"; \
         results=\"{next_results}\"; cursor=\"{next_cursor}\""
    )
}

struct CannedResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl CannedResponse {
    fn json(status: u16, headers: &[(&str, &str)], body: &str) -> CannedResponse {
        CannedResponse {
            status,
            headers: headers
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            body: body.to_string(),
        }
    }
}

struct RecordedRequest {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
}

impl RecordedRequest {
    fn query_value(&self, name: &str) -> Option<String> {
        self.query
            .iter()
            .find(|(query_name, _)| query_name == name)
            .map(|(_, value)| value.clone())
    }

    fn query_values(&self, name: &str) -> Vec<&str> {
        self.query
            .iter()
            .filter(|(query_name, _)| query_name == name)
            .map(|(_, value)| value.as_str())
            .collect()
    }

    fn header(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .find(|(header_name, _)| header_name.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }
}

/// A one-thread HTTP server on 127.0.0.1 that answers each connection with the next canned response, in order, and
/// records what it was asked. It stops accepting once the canned responses are used up.
struct MockSentry {
    address: String,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
    handle: JoinHandle<()>,
}

impl MockSentry {
    fn start(responses: Vec<CannedResponse>) -> MockSentry {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let address = listener.local_addr().expect("mock address").to_string();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&requests);
        let handle = thread::spawn(move || {
            for response in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let request = read_request(&mut stream);
                recorded.lock().expect("recorder lock").push(request);
                write_response(&mut stream, &response);
            }
        });
        MockSentry {
            address,
            requests,
            handle,
        }
    }

    fn base_url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Returns the recorded requests. Wakes the server thread with empty connections if the client sent fewer
    /// requests than there were canned responses.
    fn finish(self) -> Vec<RecordedRequest> {
        while !self.handle.is_finished() {
            let _ = std::net::TcpStream::connect(&self.address);
            thread::sleep(std::time::Duration::from_millis(5));
        }
        self.handle.join().expect("mock server thread");
        let mut requests = self.requests.lock().expect("recorder lock");
        requests
            .drain(..)
            .filter(|request| !request.method.is_empty())
            .collect()
    }
}

fn read_request(stream: &mut std::net::TcpStream) -> RecordedRequest {
    let mut raw = Vec::new();
    let mut buffer = [0_u8; 1024];
    while !raw.windows(4).any(|window| window == b"\r\n\r\n") {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => raw.extend_from_slice(&buffer[..read]),
        }
    }
    let head = String::from_utf8_lossy(&raw).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split(' ');
    let method = parts.next().unwrap_or_default().to_string();
    let target = parts.next().unwrap_or_default();
    let (path, query_text) = target.split_once('?').unwrap_or((target, ""));
    let query = query_text
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(name), percent_decode(value))
        })
        .collect();
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_string(), value.trim().to_string()))
        .collect();
    RecordedRequest {
        method,
        path: path.to_string(),
        query,
        headers,
    }
}

fn write_response(stream: &mut std::net::TcpStream, response: &CannedResponse) {
    let mut head = format!(
        "HTTP/1.1 {} Canned\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
        response.status,
        response.body.len(),
    );
    for (name, value) in &response.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(response.body.as_bytes());
    let _ = stream.flush();
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&text[index + 1..index + 3], 16)
        {
            decoded.push(byte);
            index += 3;
            continue;
        }
        if bytes[index] == b'+' {
            decoded.push(b' ');
        } else {
            decoded.push(bytes[index]);
        }
        index += 1;
    }
    String::from_utf8_lossy(&decoded).to_string()
}
