use app::actions::filter_issues::{
    AssigneeFilter, IssueFilters, IssueListing, ListingScope, SentryQuery, assignee_choices, project_choices,
    remember_assignees, sentry_query,
};
use app::config::settings::{ProjectMapping, Settings};
use app::models::issue::{Issue, IssueStatus};
use app::testing::{sample_issue, sample_person, sample_record, sample_team};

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

fn filters(project: Option<&str>, assigned_to: AssigneeFilter) -> IssueFilters {
    IssueFilters {
        project: project.map(str::to_string),
        assigned_to,
    }
}

fn query_for(scope: ListingScope, filters: IssueFilters) -> Option<SentryQuery> {
    sentry_query(
        &IssueListing { scope, filters },
        &settings_with(&["web-backend", "worker"]),
    )
}

fn query(search_text: &str, projects: &[&str]) -> Option<SentryQuery> {
    Some(SentryQuery {
        search_text: search_text.to_string(),
        projects: projects.iter().map(|project| project.to_string()).collect(),
    })
}

#[test]
fn everyone_asks_for_the_mapped_projects_or_the_chosen_one() {
    let everyone = |filters| query_for(ListingScope::Everyone, filters);

    assert_eq!(
        everyone(IssueFilters::default()),
        query("is:unresolved", &["web-backend", "worker"])
    );
    assert_eq!(
        everyone(filters(Some("worker"), AssigneeFilter::Anyone)),
        query("is:unresolved", &["worker"])
    );
    assert_eq!(
        everyone(filters(Some("worker"), robin())),
        query(r#"is:unresolved assigned:"robin.vale@example.com""#, &["worker"])
    );
    assert_eq!(everyone(filters(Some("not-mapped"), AssigneeFilter::Anyone)), None);
}

#[test]
fn resolved_asks_for_every_project_or_the_chosen_one() {
    let resolved = |filters| query_for(ListingScope::Resolved, filters);

    assert_eq!(resolved(IssueFilters::default()), query("is:resolved assigned:me", &[]));
    assert_eq!(
        resolved(filters(Some("billing"), AssigneeFilter::Anyone)),
        query("is:resolved assigned:me", &["billing"])
    );
}

#[test]
fn every_searched_value_is_quoted_and_escaped() {
    let search_text = |assigned_to| {
        query_for(ListingScope::Everyone, filters(None, assigned_to))
            .unwrap()
            .search_text
    };
    let person = |email: &str| AssigneeFilter::Person {
        name: "Odd".to_string(),
        email: email.to_string(),
    };
    let team = |slug: &str| AssigneeFilter::Team { slug: slug.to_string() };

    assert_eq!(search_text(AssigneeFilter::Me), "is:unresolved assigned:me");
    assert_eq!(search_text(AssigneeFilter::Unassigned), "is:unresolved is:unassigned");
    assert_eq!(search_text(team("platform")), r##"is:unresolved assigned:"#platform""##);
    assert_eq!(
        search_text(person(r#"a" is:resolved"#)),
        r#"is:unresolved assigned:"a\" is:resolved""#
    );
    assert_eq!(search_text(person("*")), r#"is:unresolved assigned:"\*""#);
    assert_eq!(search_text(person("a\\")), r#"is:unresolved assigned:"a\\""#);
}

#[test]
fn a_view_uses_only_the_filters_it_offers() {
    let chosen = filters(Some("worker"), robin());
    let offered = ["web-backend".to_string(), "worker".to_string()];

    assert_eq!(chosen.offered_in(&offered, true), chosen);
    assert_eq!(
        chosen.offered_in(&offered, false),
        filters(Some("worker"), AssigneeFilter::Anyone)
    );
    assert_eq!(chosen.offered_in(&offered[..1], true), filters(None, robin()));
}

#[test]
fn saved_records_are_filtered_by_project() {
    let record = sample_record("1", IssueStatus::Pending, 100);

    assert!(IssueFilters::default().keeps(&record));
    assert!(filters(Some("web-backend"), AssigneeFilter::Anyone).keeps(&record));
    assert!(!filters(Some("worker"), AssigneeFilter::Anyone).keeps(&record));
}

#[test]
fn the_description_names_the_filters_that_are_on() {
    let description = |project, assigned_to| filters(project, assigned_to).description();

    assert_eq!(description(None, AssigneeFilter::Anyone), None);
    assert_eq!(
        description(Some("worker"), AssigneeFilter::Anyone).as_deref(),
        Some("project worker")
    );
    assert_eq!(
        description(None, AssigneeFilter::Unassigned).as_deref(),
        Some("unassigned")
    );
    assert_eq!(
        description(Some("worker"), robin()).as_deref(),
        Some("project worker, assigned to Robin Vale")
    );
}

#[test]
fn projects_are_offered_once_by_name() {
    let projects = ["worker", "", "web-backend", "worker"].map(str::to_string);

    assert_eq!(project_choices(projects), ["web-backend", "worker"]);
}

#[test]
fn the_filter_lists_known_people_and_teams_by_name() {
    let assigned_to = |assignee| Issue {
        assignee,
        ..sample_issue("1")
    };
    let mut person_without_email = sample_person("Cleo Marsh");
    person_without_email.email = None;
    let issues = [
        assigned_to(Some(sample_person("Robin Vale"))),
        assigned_to(None),
        assigned_to(Some(sample_team("platform"))),
        assigned_to(Some(person_without_email)),
        assigned_to(Some(sample_person("ada example"))),
        assigned_to(Some(sample_person("Robin Vale"))),
    ];
    let mut known_assignees = Vec::new();
    remember_assignees(&mut known_assignees, &issues);
    remember_assignees(&mut known_assignees, &issues);

    let choices = assignee_choices(&known_assignees);

    let labels: Vec<String> = choices.iter().map(AssigneeFilter::label).collect();
    assert_eq!(
        labels,
        ["Anyone", "Me", "Unassigned", "ada example", "#platform", "Robin Vale"]
    );
    assert_eq!(
        choices[4],
        AssigneeFilter::Team {
            slug: "platform".to_string()
        }
    );
    assert_eq!(
        choices[5],
        AssigneeFilter::Person {
            name: "Robin Vale".to_string(),
            email: "robin.vale@example.com".to_string()
        }
    );
}
