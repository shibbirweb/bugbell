use crate::config::settings::Settings;
use crate::models::issue::{Assignee, AssigneeKind, Issue, IssueRecord};

/// What the Issue window's lists are narrowed to. It never touches the count or the notifications.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IssueFilters {
    /// `None` for all projects.
    pub project: Option<String>,
    pub assigned_to: AssigneeFilter,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AssigneeFilter {
    #[default]
    Anyone,
    Me,
    Unassigned,
    /// Sentry's search knows people by email.
    Person {
        name: String,
        email: String,
    },
    Team {
        slug: String,
    },
}

/// A list the Issue window reads from Sentry when the user opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueListing {
    pub scope: ListingScope,
    pub filters: IssueFilters,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListingScope {
    /// Unresolved issues in the projects mapped in Settings.
    Everyone,
    /// The user's own resolved issues.
    Resolved,
}

/// The parts of a Sentry request that say which issues it asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentryQuery {
    pub search_text: String,
    /// Empty for every project the token can see.
    pub projects: Vec<String>,
}

impl IssueFilters {
    /// The filters that apply in a view: a project it does not offer is left out, and so is the assignee where the view
    /// has no such filter.
    pub fn offered_in(&self, offered_projects: &[String], has_assignee_filter: bool) -> IssueFilters {
        IssueFilters {
            project: self
                .project
                .clone()
                .filter(|project| offered_projects.contains(project)),
            assigned_to: if has_assignee_filter {
                self.assigned_to.clone()
            } else {
                AssigneeFilter::Anyone
            },
        }
    }

    /// Whether a saved record stays in the New and Mine views, which hold only the user's own issues.
    pub fn keeps(&self, record: &IssueRecord) -> bool {
        self.project.as_ref().is_none_or(|project| *project == record.project)
    }

    /// Which filters are on, such as "project web-backend, assigned to Me". `None` when none is.
    pub fn description(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(project) = &self.project {
            parts.push(format!("project {project}"));
        }
        match &self.assigned_to {
            AssigneeFilter::Anyone => {}
            AssigneeFilter::Unassigned => parts.push("unassigned".to_string()),
            assigned_to => parts.push(format!("assigned to {}", assigned_to.label())),
        }
        if parts.is_empty() {
            return None;
        }
        Some(parts.join(", "))
    }
}

impl AssigneeFilter {
    pub fn label(&self) -> String {
        match self {
            AssigneeFilter::Anyone => "Anyone".to_string(),
            AssigneeFilter::Me => "Me".to_string(),
            AssigneeFilter::Unassigned => "Unassigned".to_string(),
            AssigneeFilter::Person { name, .. } => name.clone(),
            AssigneeFilter::Team { slug } => format!("#{slug}"),
        }
    }

    fn search_term(&self) -> Option<String> {
        match self {
            AssigneeFilter::Anyone => None,
            AssigneeFilter::Me => Some("assigned:me".to_string()),
            AssigneeFilter::Unassigned => Some("is:unassigned".to_string()),
            AssigneeFilter::Person { email, .. } => Some(format!("assigned:{}", quoted(email))),
            AssigneeFilter::Team { slug } => Some(format!("assigned:{}", quoted(&format!("#{slug}")))),
        }
    }
}

/// What to ask Sentry for a listing. `None` when no mapped project is left to ask about: without a project Sentry would
/// list every project the token can see.
pub fn sentry_query(listing: &IssueListing, settings: &Settings) -> Option<SentryQuery> {
    let filters = &listing.filters;
    match listing.scope {
        ListingScope::Resolved => Some(SentryQuery {
            search_text: "is:resolved assigned:me".to_string(),
            projects: filters.project.iter().cloned().collect(),
        }),
        ListingScope::Everyone => {
            let projects: Vec<String> = settings
                .projects
                .iter()
                .map(|mapping| mapping.sentry_project.clone())
                .filter(|project| filters.project.as_ref().is_none_or(|chosen| chosen == project))
                .collect();
            if projects.is_empty() {
                return None;
            }
            let search_terms: Vec<String> = [Some("is:unresolved".to_string()), filters.assigned_to.search_term()]
                .into_iter()
                .flatten()
                .collect();
            Some(SentryQuery {
                search_text: search_terms.join(" "),
                projects,
            })
        }
    }
}

/// Project names once each, by name, for the project filter.
pub fn project_choices(projects: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut choices: Vec<String> = projects.into_iter().filter(|project| !project.is_empty()).collect();
    choices.sort();
    choices.dedup();
    choices
}

/// Adds the assignees of loaded issues that are not known yet, for the assignee filter.
pub fn remember_assignees(known_assignees: &mut Vec<Assignee>, issues: &[Issue]) {
    for assignee in issues.iter().filter_map(|issue| issue.assignee.as_ref()) {
        if !known_assignees.contains(assignee) {
            known_assignees.push(assignee.clone());
        }
    }
}

/// The assignee filter's entries: Anyone, Me and Unassigned, then the known people and teams by name. A person without
/// an email is left out, because Sentry cannot search for them.
pub fn assignee_choices(known_assignees: &[Assignee]) -> Vec<AssigneeFilter> {
    let mut named_choices: Vec<AssigneeFilter> = known_assignees.iter().filter_map(assignee_filter).collect();
    named_choices.sort_by_key(|choice| choice.label().trim_start_matches('#').to_lowercase());
    let mut choices = vec![AssigneeFilter::Anyone, AssigneeFilter::Me, AssigneeFilter::Unassigned];
    choices.extend(named_choices);
    choices
}

fn assignee_filter(assignee: &Assignee) -> Option<AssigneeFilter> {
    match assignee.kind {
        AssigneeKind::User => Some(AssigneeFilter::Person {
            name: assignee.name.clone(),
            email: assignee.email.clone()?,
        }),
        AssigneeKind::Team => Some(AssigneeFilter::Team {
            slug: assignee.name.clone(),
        }),
    }
}

/// Every value in a search is quoted, so none can end early, start another term or act as a wildcard.
fn quoted(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"").replace('*', "\\*");
    format!("\"{escaped}\"")
}
