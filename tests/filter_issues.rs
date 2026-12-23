use app::actions::filter_issues::{
    AssigneeFilter, FilterField, FilterKind, IssueFilters, IssueListing, IssueView, ListingScope, SeenFilter,
    SeenPeriod, SentryQuery, project_choices, sentry_query,
};
use app::actions::sort_issues::IssueSort;
use app::config::settings::{ProjectMapping, Settings};
use app::models::issue::{IssueRecord, IssueStatus, Priority};
use app::testing::sample_record;

/// 4 January 2026, 00:00 UTC.
const NOW: i64 = 1_767_484_800;

fn settings_with(projects: &[&str]) -> Settings {
    Settings {
        projects: projects
            .iter()
            .map(|project| ProjectMapping {
                sentry_project: project.to_string(),
                repo_path: format!("/path/to/{project}").into(),
            })
            .collect(),
        ..Settings::default()
    }
}

fn robin() -> AssigneeFilter {
    AssigneeFilter::Person {
        name: "Robin Vale".to_string(),
        email: "robin.vale@example.com".to_string(),
    }
}

fn platform_team() -> AssigneeFilter {
    AssigneeFilter::Team {
        slug: "platform".to_string(),
    }
}

/// Filters with these values for one field.
fn only(field: FilterField, values: &[&str]) -> IssueFilters {
    let mut filters = IssueFilters::default();
    for value in values {
        filters.toggle_value(field, value);
    }
    filters
}

fn with_tag(name: &str, values: &[&str]) -> IssueFilters {
    let mut filters = IssueFilters::default();
    for value in values {
        filters.toggle_tag(name, value);
    }
    filters
}

fn assigned_to(assignees: &[AssigneeFilter]) -> IssueFilters {
    IssueFilters {
        assigned_to: assignees.to_vec(),
        ..IssueFilters::default()
    }
}

fn searching(search_text: &str) -> IssueFilters {
    IssueFilters {
        search_text: search_text.to_string(),
        ..IssueFilters::default()
    }
}

fn query_for(scope: ListingScope, filters: IssueFilters) -> Option<SentryQuery> {
    let listing = IssueListing {
        scope,
        filters,
        sort: IssueSort::ViewOrder,
        known_projects: vec!["billing".to_string()],
    };
    sentry_query(&listing, &settings_with(&["web-backend", "worker"]))
}

fn search_text(scope: ListingScope, filters: IssueFilters) -> String {
    query_for(scope, filters).expect("a query").search_text
}

/// Every filter alone with its search term for Sentry. Projects, environments, badges and users have none.
fn filters_with_terms() -> Vec<(IssueFilters, &'static str)> {
    let seen = |last_seen, first_seen| IssueFilters {
        last_seen,
        first_seen,
        ..IssueFilters::default()
    };
    vec![
        (assigned_to(&[AssigneeFilter::Me]), "assigned:me"),
        (assigned_to(&[AssigneeFilter::Unassigned]), "is:unassigned"),
        (assigned_to(&[robin()]), r#"assigned:"robin.vale@example.com""#),
        (assigned_to(&[platform_team()]), r##"assigned:"#platform""##),
        (
            assigned_to(&[AssigneeFilter::Me, AssigneeFilter::Unassigned, robin(), platform_team()]),
            r##"assigned:[me, none, "robin.vale@example.com", "#platform"]"##,
        ),
        (only(FilterField::Priority, &["high"]), r#"issue.priority:"high""#),
        (
            only(FilterField::Priority, &["high", "medium"]),
            r#"issue.priority:["high", "medium"]"#,
        ),
        (only(FilterField::Level, &["fatal"]), r#"level:"fatal""#),
        (only(FilterField::Release, &["1.4.2"]), r#"release:"1.4.2""#),
        (
            only(FilterField::Release, &["12.0", "13.0"]),
            r#"release:["12.0", "13.0"]"#,
        ),
        (only(FilterField::FirstRelease, &["1.4.2"]), r#"firstRelease:"1.4.2""#),
        (
            only(FilterField::ErrorType, &[r"App\Exceptions\OrderError"]),
            r#"error.type:"App\Exceptions\OrderError""#,
        ),
        (
            only(FilterField::Browser, &["Chrome"]),
            r#"tags[browser.name]:"Chrome""#,
        ),
        (only(FilterField::System, &["Mac OS X"]), r#"tags[os.name]:"Mac OS X""#),
        (only(FilterField::Category, &["outage"]), r#"issue.category:"outage""#),
        (
            only(FilterField::Url, &["https://shop.example.com/cart"]),
            r#"http.url:"https://shop.example.com/cart""#,
        ),
        (only(FilterField::HttpStatus, &["500"]), r#"http.status_code:"500""#),
        (seen(Some(SeenFilter::Within(SeenPeriod::Hour)), None), "lastSeen:-1h"),
        (
            seen(Some(SeenFilter::OlderThan(SeenPeriod::Month)), None),
            "lastSeen:+30d",
        ),
        (seen(None, Some(SeenFilter::Within(SeenPeriod::Day))), "firstSeen:-24h"),
        (
            seen(None, Some(SeenFilter::OlderThan(SeenPeriod::Week))),
            "firstSeen:+7d",
        ),
        (
            IssueFilters {
                events_at_least: Some(100),
                ..IssueFilters::default()
            },
            "timesSeen:>=100",
        ),
        (
            IssueFilters {
                is_handled: Some(false),
                ..IssueFilters::default()
            },
            "error.handled:false",
        ),
        (
            IssueFilters {
                is_handled: Some(true),
                ..IssueFilters::default()
            },
            "error.handled:true",
        ),
        (with_tag("server", &["web-8"]), r#"tags[server]:"web-8""#),
        (
            with_tag("server", &["web-8", "web-9"]),
            r#"tags[server]:["web-8", "web-9"]"#,
        ),
        (searching(" checkout failed "), r#""checkout failed""#),
        (searching("worker-1c"), r#"issue:"WORKER-1C""#),
        (searching("BILLING-22"), r#"issue:"BILLING-22""#),
        (searching(r#"is:resolved "x"#), r#""is:resolved \"x""#),
    ]
}

#[test]
fn every_filter_alone_becomes_its_search_term() {
    for (filters, term) in filters_with_terms() {
        assert_eq!(
            search_text(ListingScope::Everyone, filters.clone()),
            format!("is:unresolved {term}")
        );
        assert_eq!(
            search_text(ListingScope::Resolved, filters),
            format!("is:resolved assigned:me {term}")
        );
    }
}

#[test]
fn projects_environments_and_the_order_are_parameters() {
    let everyone = |filters| query_for(ListingScope::Everyone, filters);
    let projects = |filters| everyone(filters).map(|query| query.projects);

    assert_eq!(
        everyone(IssueFilters::default()),
        Some(SentryQuery {
            search_text: "is:unresolved".to_string(),
            projects: vec!["web-backend".to_string(), "worker".to_string()],
            environments: Vec::new(),
            sort: "date",
        })
    );
    assert_eq!(
        projects(only(FilterField::Project, &["worker"])),
        Some(vec!["worker".to_string()])
    );
    // Without a project Sentry would list every project the token can see.
    assert_eq!(projects(only(FilterField::Project, &["not-mapped"])), None);
    let resolved = query_for(ListingScope::Resolved, only(FilterField::Project, &["billing"])).unwrap();
    assert_eq!(resolved.projects, ["billing"]);
    let environments = everyone(only(FilterField::Environment, &["production", "staging"])).unwrap();
    assert_eq!(environments.environments, ["production", "staging"]);
    assert_eq!(environments.search_text, "is:unresolved");

    let names = [
        (IssueSort::LastSeen, "date"),
        (IssueSort::FirstSeen, "new"),
        (IssueSort::MostEvents, "freq"),
        (IssueSort::MostUsers, "user"),
    ];
    for (sort, name) in names {
        assert_eq!(sort.sentry_name(), name);
    }
}

#[test]
fn filters_combine_and_the_free_text_comes_last() {
    let mut filters = only(FilterField::Level, &["fatal", "error"]);
    filters.search_text = "checkout".to_string();
    filters.assigned_to = vec![AssigneeFilter::Me];
    filters.toggle_value(FilterField::Release, "1.4.2");
    filters.toggle_tag("server", "web-8");
    filters.last_seen = Some(SeenFilter::Within(SeenPeriod::Week));
    filters.events_at_least = Some(10);

    assert_eq!(
        search_text(ListingScope::Everyone, filters),
        r#"is:unresolved assigned:me level:["fatal", "error"] release:"1.4.2" tags[server]:"web-8" lastSeen:-7d timesSeen:>=10 "checkout""#
    );
}

#[test]
fn own_matches_ask_only_for_what_is_not_saved() {
    let mut filters = only(FilterField::Priority, &["high"]);
    filters.search_text = "checkout".to_string();
    filters.last_seen = Some(SeenFilter::Within(SeenPeriod::Week));
    filters.events_at_least = Some(10);
    assert!(!filters.needs_sentry());

    filters.toggle_value(FilterField::Environment, "production");
    filters.toggle_value(FilterField::Browser, "Chrome");
    filters.is_handled = Some(false);
    assert!(filters.needs_sentry());

    let query = query_for(ListingScope::OwnMatches, filters).unwrap();
    assert_eq!(
        query.search_text,
        r#"is:unresolved assigned:me tags[browser.name]:"Chrome" error.handled:false"#
    );
    assert_eq!(query.environments, ["production"]);
    assert!(with_tag("server", &["web-8"]).needs_sentry());
}

fn record() -> IssueRecord {
    IssueRecord {
        level: Some("error".to_string()),
        priority: Some(Priority::High),
        event_count: Some(100),
        user_count: Some(7),
        first_seen: Some("2026-01-01T00:00:00Z".to_string()),
        last_seen: Some("2026-01-03T23:00:00Z".to_string()),
        ..sample_record("1", IssueStatus::Snoozed, 100)
    }
}

#[test]
fn saved_records_are_filtered_by_every_saved_field() {
    let counts = |events_at_least, users_at_least| IssueFilters {
        events_at_least,
        users_at_least,
        ..IssueFilters::default()
    };
    let kept = [
        IssueFilters::default(),
        only(FilterField::Project, &["worker", "web-backend"]),
        only(FilterField::Priority, &["high"]),
        only(FilterField::Level, &["fatal", "error"]),
        only(FilterField::Badge, &["Snoozed"]),
        counts(Some(100), Some(7)),
        searching("EXAMPLE 1"),
        searching("web-1"),
        // Only Sentry can answer this one.
        only(FilterField::Release, &["1.4.2"]),
    ];
    let left_out = [
        only(FilterField::Project, &["worker"]),
        only(FilterField::Priority, &["low", "medium"]),
        only(FilterField::Level, &["fatal"]),
        only(FilterField::Badge, &["New", "Seen"]),
        counts(Some(101), None),
        counts(None, Some(8)),
        searching("checkout"),
    ];
    for filters in kept {
        assert!(filters.keeps(&record(), NOW), "{filters:?}");
    }
    for filters in left_out {
        assert!(!filters.keeps(&record(), NOW), "{filters:?}");
    }
    let unknown_priority = IssueRecord {
        priority: None,
        ..record()
    };
    assert!(!only(FilterField::Priority, &["high"]).keeps(&unknown_priority, NOW));
}

#[test]
fn dates_are_compared_with_now_up_to_the_second() {
    let hour = 3_600;
    let last_seen = NOW - hour;
    let keeps = |filter: SeenFilter, now: i64| {
        let filters = IssueFilters {
            last_seen: Some(filter),
            ..IssueFilters::default()
        };
        filters.keeps(&record(), now)
    };
    let periods = [
        (SeenPeriod::Hour, 1),
        (SeenPeriod::Day, 24),
        (SeenPeriod::Week, 7 * 24),
        (SeenPeriod::TwoWeeks, 14 * 24),
        (SeenPeriod::Month, 30 * 24),
    ];
    for (period, hours) in periods {
        let end = last_seen + hours * hour;
        assert!(keeps(SeenFilter::Within(period), end), "{period:?}");
        assert!(!keeps(SeenFilter::Within(period), end + 1), "{period:?}");
        assert!(keeps(SeenFilter::OlderThan(period), end), "{period:?}");
        assert!(!keeps(SeenFilter::OlderThan(period), end - 1), "{period:?}");
    }
    let first_seen = IssueFilters {
        first_seen: Some(SeenFilter::Within(SeenPeriod::Day)),
        ..IssueFilters::default()
    };
    assert!(!first_seen.keeps(&record(), NOW));
}

#[test]
fn a_view_uses_only_the_filters_it_offers() {
    let mut chosen = only(FilterField::Project, &["worker", "gone"]);
    chosen.toggle_value(FilterField::Badge, "Seen");
    chosen.toggle_value(FilterField::Release, "1.4.2");
    chosen.assigned_to = vec![robin()];
    chosen.users_at_least = Some(5);
    let offered = ["web-backend".to_string(), "worker".to_string()];
    let texts = |view| -> Vec<String> {
        let filters = chosen.offered_in(view, &offered).active();
        filters.into_iter().map(|filter| filter.text).collect()
    };

    assert_eq!(
        texts(IssueView::New),
        ["Project: worker", "Release: 1.4.2", "Users: 5 or more"]
    );
    assert_eq!(
        texts(IssueView::Mine),
        ["Project: worker", "Badge: Seen", "Release: 1.4.2", "Users: 5 or more"]
    );
    assert_eq!(
        texts(IssueView::Everyone),
        ["Project: worker", "Release: 1.4.2", "Assigned to: Robin Vale"]
    );
    assert_eq!(texts(IssueView::Resolved), ["Project: worker", "Release: 1.4.2"]);
}

#[test]
fn every_active_filter_is_named_and_can_be_taken_away() {
    let mut all_filters: Vec<IssueFilters> = filters_with_terms()
        .into_iter()
        .map(|(filters, _)| filters)
        .filter(|filters| filters.search_text.is_empty())
        .collect();
    all_filters.push(only(FilterField::Badge, &["Seen"]));
    all_filters.push(IssueFilters {
        users_at_least: Some(5),
        ..IssueFilters::default()
    });
    for mut filters in all_filters {
        let active = filters.active();
        assert_eq!(active.len(), 1, "{filters:?}");
        assert_eq!(filters.description(), Some(format!("{}.", active[0].text)));
        filters.remove(&active[0].kind);
        assert_eq!(filters, IssueFilters::default());
        assert_eq!(filters.description(), None);
    }

    let mut combined = with_tag("server", &["web-8", "web-9"]);
    combined.toggle_value(FilterField::Priority, "high");
    combined.last_seen = Some(SeenFilter::OlderThan(SeenPeriod::Week));
    combined.first_seen = Some(SeenFilter::Within(SeenPeriod::Hour));
    combined.is_handled = Some(false);
    combined.search_text = "cart".to_string();
    assert_eq!(
        combined.description().as_deref(),
        Some(
            "Priority: High. Last seen: more than 7 days ago. First seen: in the last hour. Error: Unhandled. \
             Tag server: web-8, web-9. Search: cart."
        )
    );
    assert_eq!(combined.active()[4].kind, FilterKind::Tag("server".to_string()));
}

#[test]
fn typed_assignees_are_an_address_or_a_team() {
    assert_eq!(AssigneeFilter::from_text(" #platform "), Some(platform_team()));
    assert_eq!(
        AssigneeFilter::from_text("robin.vale@example.com").map(|assignee| assignee.label()),
        Some("robin.vale@example.com".to_string())
    );
    for text in ["", "#", "me", "none", "robin", r"a@b\"] {
        assert_eq!(AssigneeFilter::from_text(text), None, "{text}");
    }
}

#[test]
fn projects_are_offered_once_by_name() {
    let projects = ["worker", "", "web-backend", "worker"].map(str::to_string);

    assert_eq!(project_choices(projects), ["web-backend", "worker"]);
}
