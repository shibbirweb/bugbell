use std::collections::{BTreeMap, BTreeSet};

use crate::actions::filter_issues::{AssigneeFilter, FilterField, is_email};
use crate::actions::search_sentry::is_searchable;
use crate::models::event::Event;
use crate::models::issue::{Assignee, AssigneeKind, Issue};

/// Values seen in loaded issues and events, to pick from. They live in memory only.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KnownValues {
    pub assignees: Vec<Assignee>,
    values: BTreeMap<FilterField, BTreeSet<String>>,
}

impl KnownValues {
    /// Adds the assignees of loaded issues that are not known yet.
    pub fn remember_issues(&mut self, issues: &[Issue]) {
        for assignee in issues.iter().filter_map(|issue| issue.assignee.as_ref()) {
            if !self.assignees.contains(assignee) {
                self.assignees.push(assignee.clone());
            }
        }
    }

    /// Keeps the value, unless Sentry cannot search for it.
    pub fn remember(&mut self, field: FilterField, value: &str) {
        let value = value.trim();
        if is_searchable(value) {
            self.values.entry(field).or_default().insert(value.to_string());
        }
    }

    /// Remembers a tag of a loaded event when a filter is about it.
    pub fn remember_tag(&mut self, name: &str, value: &str) {
        let field = match name {
            "environment" => FilterField::Environment,
            "release" | "sentry:release" => FilterField::Release,
            "browser.name" => FilterField::Browser,
            "os.name" => FilterField::System,
            "url" => FilterField::Url,
            "http.status_code" => FilterField::HttpStatus,
            _ => return,
        };
        self.remember(field, value);
        if field == FilterField::Release {
            self.remember(FilterField::FirstRelease, value);
        }
    }

    pub fn remember_event(&mut self, event: &Event) {
        for tag in &event.tags {
            self.remember_tag(&tag.key, &tag.value);
        }
        if let Some(release) = &event.release {
            self.remember_tag("release", release);
        }
        if let Some(request) = &event.request {
            self.remember_tag("url", &request.url);
        }
        for error_type in event
            .exceptions
            .iter()
            .filter_map(|exception| exception.kind.as_deref())
        {
            self.remember(FilterField::ErrorType, error_type);
        }
    }

    /// The known values that contain `typed_text`, by name, without the `chosen` ones.
    pub fn matching(&self, field: FilterField, typed_text: &str, chosen: &[String]) -> Vec<String> {
        let typed_text = typed_text.trim().to_lowercase();
        self.values
            .get(&field)
            .into_iter()
            .flatten()
            .filter(|value| value.to_lowercase().contains(&typed_text) && !chosen.contains(value))
            .cloned()
            .collect()
    }

    /// Me and Unassigned, then the known people and teams by name, as far as they contain `typed_text`. A person
    /// without an email is left out, because Sentry cannot search for them.
    pub fn matching_assignees(&self, typed_text: &str, chosen: &[AssigneeFilter]) -> Vec<AssigneeFilter> {
        let typed_text = typed_text.trim().to_lowercase();
        let mut people: Vec<AssigneeFilter> = self.assignees.iter().filter_map(assignee_filter).collect();
        people.sort_by_key(|assignee| assignee.label().trim_start_matches('#').to_lowercase());
        [AssigneeFilter::Me, AssigneeFilter::Unassigned]
            .into_iter()
            .chain(people)
            .filter(|assignee| assignee.label().to_lowercase().contains(&typed_text) && !chosen.contains(assignee))
            .collect()
    }
}

/// Sentry takes `me`, `none` and `my_teams` for more than a name, so a person needs a real address.
fn assignee_filter(assignee: &Assignee) -> Option<AssigneeFilter> {
    match assignee.kind {
        AssigneeKind::User => Some(AssigneeFilter::Person {
            name: assignee.name.clone(),
            email: assignee
                .email
                .clone()
                .filter(|email| is_email(email) && is_searchable(email))?,
        }),
        AssigneeKind::Team => Some(AssigneeFilter::Team {
            slug: assignee.name.clone(),
        }),
    }
}
