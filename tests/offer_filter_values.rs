use app::actions::build_prompt::preview_event;
use app::actions::filter_issues::{AssigneeFilter, FilterField};
use app::actions::offer_filter_values::KnownValues;
use app::models::issue::{Assignee, Issue};
use app::testing::{sample_issue, sample_person, sample_team};

fn assigned_to(assignee: Option<Assignee>) -> Issue {
    Issue {
        assignee,
        ..sample_issue("1")
    }
}

fn person_with(email: Option<&str>) -> Assignee {
    Assignee {
        email: email.map(str::to_string),
        ..sample_person("Cleo Marsh")
    }
}

#[test]
fn people_and_teams_of_loaded_issues_are_offered_by_name() {
    let issues = [
        assigned_to(Some(sample_person("Robin Vale"))),
        assigned_to(None),
        assigned_to(Some(sample_team("platform"))),
        assigned_to(Some(person_with(None))),
        assigned_to(Some(sample_person("ada example"))),
        assigned_to(Some(sample_person("Robin Vale"))),
    ];
    let mut known_values = KnownValues::default();
    known_values.remember_issues(&issues);
    known_values.remember_issues(&issues);
    let labels = |typed_text: &str, chosen: &[AssigneeFilter]| -> Vec<String> {
        let assignees = known_values.matching_assignees(typed_text, chosen);
        assignees.iter().map(AssigneeFilter::label).collect()
    };

    assert_eq!(
        labels("", &[]),
        ["Me", "Unassigned", "ada example", "#platform", "Robin Vale"]
    );
    assert_eq!(labels(" ROB", &[]), ["Robin Vale"]);
    assert_eq!(
        labels("", &[AssigneeFilter::Me]),
        ["Unassigned", "ada example", "#platform", "Robin Vale"]
    );
}

#[test]
fn a_name_that_means_something_else_to_sentry_is_no_person() {
    for email in ["me", "none", "my_teams", "#platform", "@example.com", "cleo@"] {
        let mut known_values = KnownValues::default();
        known_values.remember_issues(&[assigned_to(Some(person_with(Some(email))))]);

        let assignees = known_values.matching_assignees("", &[]);

        assert_eq!(assignees, [AssigneeFilter::Me, AssigneeFilter::Unassigned], "{email}");
    }
}

#[test]
fn values_of_a_loaded_event_are_offered_and_personal_tags_are_not() {
    let mut known_values = KnownValues::default();
    known_values.remember_event(&preview_event());
    known_values.remember_tag("user", "robin.vale@example.com");
    known_values.remember_tag("environment", "staging");
    known_values.remember_tag("release", r"odd\");
    let production = ["production".to_string()];

    assert_eq!(
        known_values.matching(FilterField::Environment, "", &[]),
        ["production", "staging"]
    );
    assert_eq!(
        known_values.matching(FilterField::Environment, "", &production),
        ["staging"]
    );
    assert_eq!(known_values.matching(FilterField::Environment, "PROD", &[]), production);
    assert!(!known_values.matching(FilterField::ErrorType, "", &[]).is_empty());
    let releases = known_values.matching(FilterField::Release, "odd", &[]);
    assert!(releases.is_empty(), "{releases:?}");
    assert!(!format!("{known_values:?}").contains("robin"));
}
