use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};

use app::actions::load_issue_details::{DetailAnswer, DetailQuery, EventChoice};
use app::config::settings::Settings;
use app::models::event_details::DetailField;
use app::services::sentry::SentryClient;
use app::services::sentry_details::DetailsSource;
use app::services::sentry_details_json::{
    parse_attachments, parse_event_details, parse_feedback, parse_issue_details, parse_suspect_commits,
    parse_tag_spreads,
};
use app::support::errors::AppError;

const EVENT: &str = include_str!("fixtures/issue_details/event.json");
const ISSUE: &str = include_str!("fixtures/issue_details/issue.json");
const TAGS: &str = include_str!("fixtures/issue_details/tags.json");
const FEEDBACK: &str = include_str!("fixtures/issue_details/feedback.json");
const ATTACHMENTS: &str = include_str!("fixtures/issue_details/attachments.json");
const COMMITS: &str = include_str!("fixtures/issue_details/commits.json");
const EVENT_ID: &str = "4f1c9e0b7a2d4c58b6e3d1f0a9c87b65";

fn value_of<'a>(fields: &'a [DetailField], name: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|field| field.name == name)
        .map(|field| field.value.as_ref())
}

#[test]
fn a_full_event_keeps_every_part() {
    let event = parse_event_details(EVENT).unwrap();
    assert_eq!(event.id.as_deref(), Some(EVENT_ID));
    assert_eq!(event.created_at.as_deref(), Some("2026-12-23T14:41:55Z"));
    assert_eq!(
        event.previous_event_id.as_deref(),
        Some("0a1b2c3d4e5f60718293a4b5c6d7e8f9")
    );
    assert_eq!(event.next_event_id, None);

    assert_eq!(event.exceptions.len(), 2);
    let last_exception = &event.exceptions[1];
    assert_eq!(last_exception.title.as_deref(), Some("TypeError"));
    assert_eq!(last_exception.note.as_deref(), Some("Unhandled, mechanism middleware"));
    let failing_frame = last_exception.frames.last().unwrap();
    assert_eq!(failing_frame.frame.line, Some(42));
    assert!(failing_frame.frame.is_in_app);
    assert_eq!(failing_frame.frame.source_lines.len(), 5);
    assert_eq!(value_of(&failing_frame.variables, "cart"), Some("undefined"));
    assert_eq!(value_of(&failing_frame.variables, "order.shipping"), Some("4.5"));

    assert_eq!(event.breadcrumbs.len(), 4);
    assert_eq!(value_of(&event.breadcrumbs[1].data, "status_code"), Some("404"));
    assert_eq!(event.breadcrumbs[2].level.as_deref(), Some("warning"));

    let request = event.request.unwrap();
    assert_eq!(request.method.as_deref(), Some("POST"));
    assert_eq!(value_of(&request.query, "coupon"), Some("WINTER"));
    assert_eq!(value_of(&request.headers, "Content-Type"), Some("application/json"));
    assert_eq!(value_of(&request.cookies, "session"), Some("[Filtered]"));
    assert!(request.body.unwrap().contains("\"orderId\": \"ORD-1042\""));

    assert_eq!(value_of(&event.user, "ip_address"), Some("203.0.113.24"));
    assert_eq!(value_of(&event.user, "name"), None);
    assert_eq!(value_of(&event.tags, "server_name"), Some("web-2"));
    assert_eq!(event.contexts.len(), 3);
    assert!(
        event
            .contexts
            .iter()
            .all(|context| value_of(&context.fields, "type").is_none())
    );
    assert_eq!(value_of(&event.additional_data, "cart_size"), Some("2"));
    assert_eq!(value_of(&event.other, "Size in bytes"), Some("18432"));
}

#[test]
fn an_event_with_nothing_in_it_is_empty() {
    let event = parse_event_details("{}").unwrap();
    assert_eq!(event, Default::default());
}

#[test]
fn odd_types_leave_out_only_themselves() {
    let event = parse_event_details(
        r#"{
            "eventID": 17, "dateCreated": [], "tags": {"a": 1}, "contexts": "none", "user": "someone",
            "context": [1, 2], "occurrence": {"evidenceDisplay": [{"name": "Query", "value": "SELECT 1"}, 5]},
            "entries": [
                7,
                {"type": "exception", "data": {"values": [null, "text", {"type": 5, "value": {"a": 1},
                    "stacktrace": {"frames": [3, {"function": null, "absPath": "/srv/app.js", "lineNo": "12",
                    "context": [[1, "good"], ["x", 2], 9], "inApp": "yes", "vars": ["a"]}]}}]}},
                {"type": "breadcrumbs", "data": null},
                {"type": "request", "data": {"query": "a=1&b=2", "data": "plain body", "headers": {"Accept": "*/*"}}},
                {"type": "message", "data": {"formatted": "Import stopped"}},
                {"type": "threads", "data": {"values": [{"id": 4, "crashed": true, "stacktrace": {"frames": [{"function": "run"}]}}, {"id": 5}]}},
                {"type": "debugmeta", "data": {"images": ["one"]}}
            ]
        }"#,
    )
    .unwrap();
    assert_eq!(event.id.as_deref(), Some("17"));
    assert!(event.tags.is_empty() && event.contexts.is_empty() && event.user.is_empty());
    assert_eq!(value_of(&event.evidence, "Query"), Some("SELECT 1"));
    assert_eq!(event.exceptions.len(), 1);
    assert_eq!(event.exceptions[0].title.as_deref(), Some("5"));
    let frame = &event.exceptions[0].frames[0].frame;
    assert_eq!(frame.file.as_deref(), Some("/srv/app.js"));
    assert_eq!(frame.line, Some(12));
    assert!(!frame.is_in_app);
    assert_eq!(frame.source_lines, vec![(1, "good".to_string())]);
    let request = event.request.unwrap();
    assert_eq!(value_of(&request.query, ""), Some("a=1&b=2"));
    assert_eq!(request.body.as_deref(), Some("plain body"));
    assert_eq!(value_of(&request.headers, "Accept"), Some("*/*"));
    assert_eq!(event.message.as_deref(), Some("Import stopped"));
    assert_eq!(event.threads.len(), 1);
    assert_eq!(event.threads[0].title.as_deref(), Some("Thread 4"));
    assert!(value_of(&event.other, "debugmeta").is_some());
}

#[test]
fn the_issue_keeps_counts_releases_and_activity() {
    let issue = parse_issue_details(ISSUE).unwrap();
    assert_eq!(issue.event_count, Some(1_284));
    assert_eq!(issue.user_count, Some(312));
    assert_eq!(issue.first_release.as_deref(), Some("web-backend@2.11.0"));
    assert_eq!(issue.last_24_hours.len(), 24);
    assert_eq!(issue.last_30_days.len(), 30);
    assert_eq!(issue.activity.len(), 5);
    assert_eq!(issue.activity[0].author.as_deref(), Some("Robin Vale"));
    assert_eq!(issue.activity[2].author, None);
    assert_eq!(issue.user_report_count, Some(1));
    assert_eq!(value_of(&issue.other, "Participants"), Some("Ada Example, Robin Vale"));
    assert_eq!(value_of(&issue.other, "Status details"), None);
    assert_eq!(parse_issue_details("{}").unwrap(), Default::default());
    let odd_issue = r#"{"count": -1, "stats": {"24h": [[1, 2], ["x"], null]}, "activity": [{}, 3], "firstRelease": 4}"#;
    let odd_issue = parse_issue_details(odd_issue).unwrap();
    assert_eq!(odd_issue.event_count, None);
    assert_eq!(odd_issue.last_24_hours.len(), 1);
    assert!(odd_issue.activity.is_empty());
}

#[test]
fn lists_keep_what_can_be_read() {
    let tag_spreads = parse_tag_spreads(TAGS).unwrap();
    assert_eq!(tag_spreads.len(), 5);
    assert_eq!(tag_spreads[0].total, 1_000);
    assert_eq!(tag_spreads[0].values[0].count, 620);
    let odd_tags = r#"[{"key": "a", "topValues": []}, 4, {"key": "b", "topValues": [{"value": "", "count": 3}]}]"#;
    let odd_tags = parse_tag_spreads(odd_tags).unwrap();
    assert_eq!(odd_tags.len(), 1);
    assert_eq!(odd_tags[0].values[0].value, "(empty)");
    assert_eq!(odd_tags[0].total, 3);

    assert_eq!(parse_feedback(FEEDBACK).unwrap()[0].name.as_deref(), Some("Noor Demo"));
    assert!(parse_feedback(r#"[{"name": "Nobody"}]"#).unwrap().is_empty());
    assert_eq!(parse_attachments(ATTACHMENTS).unwrap()[0].bytes, Some(2_310));
    let commits = parse_suspect_commits(COMMITS).unwrap();
    assert_eq!(commits[0].author.as_deref(), Some("Robin Vale"));
    assert_eq!(&*commits[0].message, "Expire carts after 30 minutes");
}

#[test]
fn an_answer_that_is_not_what_it_should_be_is_an_error() {
    for body in ["", "<html>", "[]", "\"text\""] {
        assert!(
            matches!(parse_event_details(body), Err(AppError::SentryResponse { .. })),
            "{body}"
        );
        assert!(
            matches!(parse_issue_details(body), Err(AppError::SentryResponse { .. })),
            "{body}"
        );
    }
    assert!(matches!(parse_tag_spreads("{}"), Err(AppError::SentryResponse { .. })));
}

#[test]
fn every_query_is_one_get_request_to_its_own_address() {
    let issue_path = "/api/0/organizations/acme/issues/45%2F1";
    let expected = [
        (DetailQuery::Issue, format!("{issue_path}/"), ISSUE),
        (
            DetailQuery::Event(EventChoice::Latest),
            format!("{issue_path}/events/latest/"),
            EVENT,
        ),
        (
            DetailQuery::Event(EventChoice::Oldest),
            format!("{issue_path}/events/oldest/"),
            EVENT,
        ),
        (
            DetailQuery::Event(EventChoice::Exact(EVENT_ID.to_string())),
            format!("{issue_path}/events/{EVENT_ID}/"),
            EVENT,
        ),
        (DetailQuery::TagSpreads, format!("{issue_path}/tags/"), TAGS),
        (DetailQuery::Feedback, format!("{issue_path}/user-reports/"), FEEDBACK),
        (
            DetailQuery::Attachments,
            format!("{issue_path}/attachments/"),
            ATTACHMENTS,
        ),
        (
            DetailQuery::SuspectCommits {
                event_id: EVENT_ID.to_string(),
            },
            format!("/api/0/projects/acme/web-backend/events/{EVENT_ID}/committers/"),
            COMMITS,
        ),
    ];
    for (query, path, body) in expected {
        let (address, server) = answer_once(200, body);
        let answer = fetch(&address, &query);
        let request = server.join().unwrap();
        assert!(answer.is_ok(), "{query:?}: {answer:?}");
        assert!(request.starts_with(&format!("GET {path} HTTP/1.1\r\n")), "{request}");
        assert!(
            request.to_lowercase().contains("authorization: bearer test-token\r\n"),
            "{query:?}"
        );
    }
}

#[test]
fn what_an_issue_may_not_have_is_empty_and_the_rest_is_an_error() {
    let not_found = |query: DetailQuery| {
        let (address, server) = answer_once(404, "{}");
        let answer = fetch(&address, &query);
        server.join().unwrap();
        answer
    };
    assert_eq!(not_found(DetailQuery::Issue), Err(AppError::SentryIssueNotFound));
    assert_eq!(
        not_found(DetailQuery::Event(EventChoice::Latest)),
        Err(AppError::SentryNoEvent)
    );
    assert_eq!(
        not_found(DetailQuery::TagSpreads),
        Ok(DetailAnswer::TagSpreads(Vec::new()))
    );
    assert_eq!(
        not_found(DetailQuery::Attachments),
        Ok(DetailAnswer::Attachments(Vec::new()))
    );
    let commits_query = DetailQuery::SuspectCommits {
        event_id: EVENT_ID.to_string(),
    };
    assert_eq!(
        not_found(commits_query.clone()),
        Ok(DetailAnswer::SuspectCommits(Vec::new()))
    );
    let (address, server) = answer_once(403, "{}");
    assert_eq!(fetch(&address, &commits_query), Err(AppError::SentryMissingScope));
    server.join().unwrap();
}

fn fetch(address: &str, query: &DetailQuery) -> Result<DetailAnswer, AppError> {
    let settings = Settings {
        sentry_base_url: format!("http://{address}"),
        org_slug: "acme".to_string(),
        ..Settings::default()
    };
    SentryClient::new().fetch_details(&settings, "test-token", "45/1", "web-backend", query)
}

/// A server on 127.0.0.1 that answers one request and gives back what it was sent.
fn answer_once(status: u16, body: &str) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
    let address = listener.local_addr().expect("mock address").to_string();
    let answer = format!(
        "HTTP/1.1 {status} Canned\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a request");
        let mut request = Vec::new();
        let mut buffer = [0_u8; 1024];
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            match stream.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(read_count) => request.extend_from_slice(&buffer[..read_count]),
            }
        }
        let _ = stream.write_all(answer.as_bytes());
        String::from_utf8_lossy(&request).to_string()
    });
    (address, server)
}
