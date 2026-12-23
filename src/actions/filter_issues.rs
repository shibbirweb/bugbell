use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::actions::describe_issue::seen_at;
use crate::actions::search_sentry::{is_searchable, quoted, short_id_in, tag_key, term};
use crate::actions::sort_issues::IssueSort;
use crate::config::settings::Settings;
use crate::models::issue::IssueRecord;

/// New and Mine come from the state file. Everyone and Resolved are read from Sentry, only when the user asks for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueView {
    New,
    Mine,
    Everyone,
    Resolved,
}

impl IssueView {
    pub fn is_from_sentry(self) -> bool {
        matches!(self, IssueView::Everyone | IssueView::Resolved)
    }
}

/// What the Issue window's lists are narrowed to. Every filter that is set must match, and one with several values
/// matches any of them. It never touches the count or the notifications.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IssueFilters {
    /// The text of the search box. Never saved.
    #[serde(skip)]
    pub search_text: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<FilterField, Vec<String>>,
    /// Empty for anyone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub assigned_to: Vec<AssigneeFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<SeenFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_seen: Option<SeenFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub events_at_least: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub users_at_least: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_handled: Option<bool>,
    /// Any other tag by its name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub tags: BTreeMap<String, Vec<String>>,
}

/// A filter whose values are texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterField {
    Project,
    Priority,
    Level,
    /// Bugbell's own status of an issue.
    Badge,
    Environment,
    Release,
    FirstRelease,
    ErrorType,
    Browser,
    System,
    Category,
    Url,
    HttpStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssigneeFilter {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeenFilter {
    Within(SeenPeriod),
    OlderThan(SeenPeriod),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeenPeriod {
    Hour,
    Day,
    Week,
    TwoWeeks,
    Month,
}

/// One filter of the panel, to name it or to take it away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterKind {
    Values(FilterField),
    AssignedTo,
    LastSeen,
    FirstSeen,
    EventsAtLeast,
    UsersAtLeast,
    Handled,
    Tag(String),
}

/// A filter that is on, with its text for the user, such as "Priority: High, Medium".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveFilter {
    pub kind: FilterKind,
    pub text: String,
}

/// A list the Issue window asks Sentry for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueListing {
    pub scope: ListingScope,
    pub filters: IssueFilters,
    pub sort: IssueSort,
    /// Projects beside the mapped ones, to tell a short id in the search box from any other text.
    pub known_projects: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListingScope {
    /// Unresolved issues in the projects mapped in Settings.
    Everyone,
    /// The user's own resolved issues.
    Resolved,
    /// The user's own unresolved issues, only by the filters that the saved records cannot answer.
    OwnMatches,
}

/// The parts of a Sentry request that say which issues it asks for, and in which order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentryQuery {
    pub search_text: String,
    /// Empty for every project the token can see.
    pub projects: Vec<String>,
    /// Empty for every environment.
    pub environments: Vec<String>,
    pub sort: &'static str,
}

impl IssueFilters {
    /// The filters that apply in a view. One that the view does not offer is left out, and so is a project that is not
    /// among `offered_projects`.
    pub fn offered_in(&self, view: IssueView, offered_projects: &[String]) -> IssueFilters {
        let mut filters = self.clone();
        filters.values.retain(|field, values| {
            if *field == FilterField::Project {
                values.retain(|project| offered_projects.contains(project));
            }
            field.is_offered_in(view) && !values.is_empty()
        });
        filters
            .tags
            .retain(|name, values| tag_key(name).is_some() && !values.is_empty());
        if view != IssueView::Everyone {
            filters.assigned_to.clear();
        }
        if view.is_from_sentry() {
            filters.users_at_least = None;
        }
        filters
    }

    pub fn values_of(&self, field: FilterField) -> &[String] {
        self.values.get(&field).map(Vec::as_slice).unwrap_or_default()
    }

    /// Adds the value, or takes it away when it is there.
    pub fn toggle_value(&mut self, field: FilterField, value: &str) {
        toggle(self.values.entry(field).or_default(), value.to_string());
        self.values.retain(|_, values| !values.is_empty());
    }

    pub fn toggle_assignee(&mut self, assignee: AssigneeFilter) {
        toggle(&mut self.assigned_to, assignee);
    }

    pub fn toggle_tag(&mut self, name: &str, value: &str) {
        toggle(self.tags.entry(name.to_string()).or_default(), value.to_string());
        self.tags.retain(|_, values| !values.is_empty());
    }

    pub fn remove(&mut self, kind: &FilterKind) {
        match kind {
            FilterKind::Values(field) => {
                self.values.remove(field);
            }
            FilterKind::AssignedTo => self.assigned_to.clear(),
            FilterKind::LastSeen => self.last_seen = None,
            FilterKind::FirstSeen => self.first_seen = None,
            FilterKind::EventsAtLeast => self.events_at_least = None,
            FilterKind::UsersAtLeast => self.users_at_least = None,
            FilterKind::Handled => self.is_handled = None,
            FilterKind::Tag(name) => {
                self.tags.remove(name);
            }
        }
    }

    /// The filters that are on, in the order of the panel. The search text is not one of them.
    pub fn active(&self) -> Vec<ActiveFilter> {
        let mut active = Vec::new();
        let mut add = |kind: FilterKind, text: String| active.push(ActiveFilter { kind, text });
        for (field, values) in &self.values {
            let labels: Vec<&str> = values.iter().map(|value| field.value_label(value)).collect();
            add(
                FilterKind::Values(*field),
                format!("{}: {}", field.label(), labels.join(", ")),
            );
        }
        if !self.assigned_to.is_empty() {
            let labels: Vec<String> = self.assigned_to.iter().map(AssigneeFilter::label).collect();
            add(FilterKind::AssignedTo, format!("Assigned to: {}", labels.join(", ")));
        }
        if let Some(last_seen) = self.last_seen {
            add(FilterKind::LastSeen, format!("Last seen: {}", last_seen.label()));
        }
        if let Some(first_seen) = self.first_seen {
            add(FilterKind::FirstSeen, format!("First seen: {}", first_seen.label()));
        }
        if let Some(event_count) = self.events_at_least {
            add(FilterKind::EventsAtLeast, format!("Events: {event_count} or more"));
        }
        if let Some(user_count) = self.users_at_least {
            add(FilterKind::UsersAtLeast, format!("Users: {user_count} or more"));
        }
        if let Some(is_handled) = self.is_handled {
            add(FilterKind::Handled, format!("Error: {}", handled_label(is_handled)));
        }
        for (name, values) in &self.tags {
            add(
                FilterKind::Tag(name.clone()),
                format!("Tag {name}: {}", values.join(", ")),
            );
        }
        active
    }

    /// Names everything that narrows the list, such as "Project: worker. Assigned to: Me." `None` when nothing does.
    pub fn description(&self) -> Option<String> {
        let mut parts: Vec<String> = self.active().into_iter().map(|filter| filter.text).collect();
        let search_text = self.search_text.trim();
        if !search_text.is_empty() {
            parts.push(format!("Search: {search_text}"));
        }
        if parts.is_empty() {
            return None;
        }
        Some(format!("{}.", parts.join(". ")))
    }

    /// Whether a saved record matches, as far as records have the fields. A record that misses the value of a filter
    /// does not match it.
    pub fn keeps(&self, record: &IssueRecord, now: i64) -> bool {
        let has_values = self.values.iter().all(|(field, values)| {
            if !field.is_saved() {
                return true;
            }
            field
                .saved_value(record)
                .is_some_and(|saved_value| values.contains(&saved_value))
        });
        let was_seen = |filter: Option<SeenFilter>, time: &Option<String>| {
            filter.is_none_or(|filter| seen_at(time.as_deref()).is_some_and(|seen_at| filter.keeps(seen_at, now)))
        };
        let is_enough = |minimum: Option<u64>, count: Option<u64>| {
            minimum.is_none_or(|minimum| count.is_some_and(|count| count >= minimum))
        };
        let search_text = self.search_text.trim().to_lowercase();
        has_values
            && was_seen(self.last_seen, &record.last_seen)
            && was_seen(self.first_seen, &record.first_seen)
            && is_enough(self.events_at_least, record.event_count)
            && is_enough(self.users_at_least, record.user_count)
            && (record.title.to_lowercase().contains(&search_text)
                || record.short_id.to_lowercase().contains(&search_text))
    }

    /// Whether a filter is on that the saved records have no field for, so only Sentry can answer it.
    pub fn needs_sentry(&self) -> bool {
        self.is_handled.is_some() || !self.tags.is_empty() || self.values.keys().any(|field| !field.is_saved())
    }

    /// What may be saved: the assignee only as Me and Unassigned, no search text, and no tag about a person.
    pub fn without_people(&self) -> IssueFilters {
        let mut filters = self.clone();
        filters.search_text.clear();
        filters
            .assigned_to
            .retain(|assignee| matches!(assignee, AssigneeFilter::Me | AssigneeFilter::Unassigned));
        filters
            .tags
            .retain(|name, values| !is_personal_name(name) && !values.iter().any(|value| value.contains('@')));
        if filters.values_of(FilterField::Url).iter().any(|url| url.contains('@')) {
            filters.values.remove(&FilterField::Url);
        }
        filters
    }

    /// The search terms for what the saved records cannot answer.
    fn remote_terms(&self) -> Vec<String> {
        self.terms(|field| !field.is_saved())
    }

    fn all_terms(&self) -> Vec<String> {
        let mut terms: Vec<String> = assigned_term(&self.assigned_to).into_iter().collect();
        terms.extend(self.terms(|_| true));
        if let Some(last_seen) = self.last_seen {
            terms.push(format!("lastSeen:{}", last_seen.search_value()));
        }
        if let Some(first_seen) = self.first_seen {
            terms.push(format!("firstSeen:{}", first_seen.search_value()));
        }
        if let Some(event_count) = self.events_at_least {
            terms.push(format!("timesSeen:>={event_count}"));
        }
        terms
    }

    fn terms(&self, is_wanted: impl Fn(FilterField) -> bool) -> Vec<String> {
        let mut terms = Vec::new();
        for (field, values) in &self.values {
            if let Some(search_key) = field.search_key().filter(|_| is_wanted(*field)) {
                terms.extend(term(search_key, values));
            }
        }
        if let Some(is_handled) = self.is_handled {
            terms.push(format!("error.handled:{is_handled}"));
        }
        for (name, values) in &self.tags {
            if let Some(search_key) = tag_key(name) {
                terms.extend(term(&search_key, values));
            }
        }
        terms
    }
}

impl FilterField {
    pub fn label(self) -> &'static str {
        match self {
            FilterField::Project => "Project",
            FilterField::Priority => "Priority",
            FilterField::Level => "Level",
            FilterField::Badge => "Badge",
            FilterField::Environment => "Environment",
            FilterField::Release => "Release",
            FilterField::FirstRelease => "First release",
            FilterField::ErrorType => "Error type",
            FilterField::Browser => "Browser",
            FilterField::System => "System",
            FilterField::Category => "Category",
            FilterField::Url => "URL",
            FilterField::HttpStatus => "HTTP status",
        }
    }

    /// For the ids of the controls.
    pub fn id(self) -> &'static str {
        match self {
            FilterField::Project => "project",
            FilterField::Priority => "priority",
            FilterField::Level => "level",
            FilterField::Badge => "badge",
            FilterField::Environment => "environment",
            FilterField::Release => "release",
            FilterField::FirstRelease => "first-release",
            FilterField::ErrorType => "error-type",
            FilterField::Browser => "browser",
            FilterField::System => "system",
            FilterField::Category => "category",
            FilterField::Url => "url",
            FilterField::HttpStatus => "http-status",
        }
    }

    /// The values to choose from with their names, for a field that has no others. Empty for a field of free texts.
    pub fn fixed_values(self) -> &'static [(&'static str, &'static str)] {
        match self {
            FilterField::Priority => &[("high", "High"), ("medium", "Medium"), ("low", "Low")],
            FilterField::Level => &[
                ("fatal", "Fatal"),
                ("error", "Error"),
                ("warning", "Warning"),
                ("info", "Info"),
                ("debug", "Debug"),
            ],
            FilterField::Badge => &[
                ("New", "New"),
                ("Snoozed", "Snoozed"),
                ("Ignored", "Ignored"),
                ("Opened", "Opened"),
                ("Seen", "Seen"),
            ],
            FilterField::Category => &[
                ("error", "Error"),
                ("performance", "Performance"),
                ("frontend", "Frontend"),
                ("outage", "Outage"),
            ],
            _ => &[],
        }
    }

    pub fn is_offered_in(self, view: IssueView) -> bool {
        // Everything in New is new, and the other lists hold issues that have no badge.
        self != FilterField::Badge || view == IssueView::Mine
    }

    /// Whether the saved records have this field.
    pub fn is_saved(self) -> bool {
        matches!(
            self,
            FilterField::Project | FilterField::Priority | FilterField::Level | FilterField::Badge
        )
    }

    fn value_label(self, value: &str) -> &str {
        self.fixed_values()
            .iter()
            .find(|(fixed_value, _)| *fixed_value == value)
            .map_or(value, |(_, label)| *label)
    }

    fn saved_value(self, record: &IssueRecord) -> Option<String> {
        match self {
            FilterField::Project => Some(record.project.clone()),
            FilterField::Priority => record.priority.map(|priority| priority.label().to_lowercase()),
            FilterField::Level => record.level.clone(),
            FilterField::Badge => Some(record.status.label().to_string()),
            _ => None,
        }
    }

    /// The key in Sentry's search. Projects and environments are parameters of the request instead.
    fn search_key(self) -> Option<&'static str> {
        match self {
            FilterField::Project | FilterField::Environment | FilterField::Badge => None,
            FilterField::Priority => Some("issue.priority"),
            FilterField::Level => Some("level"),
            FilterField::Release => Some("release"),
            FilterField::FirstRelease => Some("firstRelease"),
            FilterField::ErrorType => Some("error.type"),
            FilterField::Browser => Some("tags[browser.name]"),
            FilterField::System => Some("tags[os.name]"),
            FilterField::Category => Some("issue.category"),
            FilterField::Url => Some("http.url"),
            FilterField::HttpStatus => Some("http.status_code"),
        }
    }
}

impl AssigneeFilter {
    pub fn label(&self) -> String {
        match self {
            AssigneeFilter::Me => "Me".to_string(),
            AssigneeFilter::Unassigned => "Unassigned".to_string(),
            AssigneeFilter::Person { name, .. } => name.clone(),
            AssigneeFilter::Team { slug } => format!("#{slug}"),
        }
    }

    /// Reads what the user typed: an email address or a team as `#name`.
    pub fn from_text(text: &str) -> Option<AssigneeFilter> {
        let text = text.trim();
        if !is_searchable(text) {
            return None;
        }
        if let Some(slug) = text.strip_prefix('#') {
            return (!slug.is_empty()).then(|| AssigneeFilter::Team { slug: slug.to_string() });
        }
        is_email(text).then(|| AssigneeFilter::Person {
            name: text.to_string(),
            email: text.to_string(),
        })
    }

    fn search_value(&self) -> String {
        match self {
            AssigneeFilter::Me => "me".to_string(),
            AssigneeFilter::Unassigned => "none".to_string(),
            AssigneeFilter::Person { email, .. } => quoted(email),
            AssigneeFilter::Team { slug } => quoted(&format!("#{slug}")),
        }
    }
}

impl SeenFilter {
    pub fn all() -> [SeenFilter; 10] {
        let periods = SeenPeriod::all();
        std::array::from_fn(|position| match periods.get(position) {
            Some(period) => SeenFilter::Within(*period),
            None => SeenFilter::OlderThan(periods[position - periods.len()]),
        })
    }

    pub fn label(self) -> String {
        match self {
            SeenFilter::Within(period) => format!("in the last {}", period.label()),
            SeenFilter::OlderThan(period) => format!("more than {} ago", period.length_label()),
        }
    }

    fn keeps(self, seen_at: i64, now: i64) -> bool {
        match self {
            SeenFilter::Within(period) => seen_at >= now - period.seconds(),
            SeenFilter::OlderThan(period) => seen_at <= now - period.seconds(),
        }
    }

    fn search_value(self) -> String {
        match self {
            SeenFilter::Within(period) => format!("-{}", period.search_value()),
            SeenFilter::OlderThan(period) => format!("+{}", period.search_value()),
        }
    }
}

impl SeenPeriod {
    fn all() -> [SeenPeriod; 5] {
        [
            SeenPeriod::Hour,
            SeenPeriod::Day,
            SeenPeriod::Week,
            SeenPeriod::TwoWeeks,
            SeenPeriod::Month,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            SeenPeriod::Hour => "hour",
            _ => self.length_label(),
        }
    }

    fn length_label(self) -> &'static str {
        match self {
            SeenPeriod::Hour => "1 hour",
            SeenPeriod::Day => "24 hours",
            SeenPeriod::Week => "7 days",
            SeenPeriod::TwoWeeks => "14 days",
            SeenPeriod::Month => "30 days",
        }
    }

    fn seconds(self) -> i64 {
        let hours = match self {
            SeenPeriod::Hour => 1,
            SeenPeriod::Day => 24,
            SeenPeriod::Week => 7 * 24,
            SeenPeriod::TwoWeeks => 14 * 24,
            SeenPeriod::Month => 30 * 24,
        };
        hours * 3_600
    }

    fn search_value(self) -> &'static str {
        match self {
            SeenPeriod::Hour => "1h",
            SeenPeriod::Day => "24h",
            SeenPeriod::Week => "7d",
            SeenPeriod::TwoWeeks => "14d",
            SeenPeriod::Month => "30d",
        }
    }
}

impl FilterKind {
    /// For the ids of the controls.
    pub fn id(&self) -> String {
        match self {
            FilterKind::Values(field) => field.id().to_string(),
            FilterKind::AssignedTo => "assignee".to_string(),
            FilterKind::LastSeen => "last-seen".to_string(),
            FilterKind::FirstSeen => "first-seen".to_string(),
            FilterKind::EventsAtLeast => "events".to_string(),
            FilterKind::UsersAtLeast => "users".to_string(),
            FilterKind::Handled => "handled".to_string(),
            FilterKind::Tag(name) => format!("tag-{name}"),
        }
    }
}

pub fn handled_label(is_handled: bool) -> &'static str {
    if is_handled { "Handled" } else { "Unhandled" }
}

/// What to ask Sentry for a listing. `None` when no mapped project is left to ask about: without a project Sentry would
/// list every project the token can see.
pub fn sentry_query(listing: &IssueListing, settings: &Settings) -> Option<SentryQuery> {
    let filters = &listing.filters;
    let mapped_projects = settings.projects.iter().map(|mapping| mapping.sentry_project.clone());
    let mut projects = filters.values_of(FilterField::Project).to_vec();
    if listing.scope == ListingScope::Everyone {
        projects = mapped_projects
            .clone()
            .filter(|project| projects.is_empty() || projects.contains(project))
            .collect();
        if projects.is_empty() {
            return None;
        }
    }
    let mut terms = Vec::new();
    match listing.scope {
        ListingScope::Everyone => {
            terms.push("is:unresolved".to_string());
            terms.extend(filters.all_terms());
        }
        ListingScope::Resolved => {
            terms.push("is:resolved assigned:me".to_string());
            terms.extend(filters.all_terms());
        }
        ListingScope::OwnMatches => {
            terms.push("is:unresolved assigned:me".to_string());
            terms.extend(filters.remote_terms());
        }
    }
    let search_text = filters.search_text.trim();
    if !search_text.is_empty() && listing.scope != ListingScope::OwnMatches {
        let known_projects: Vec<String> = mapped_projects.chain(listing.known_projects.iter().cloned()).collect();
        // Free text comes last: Sentry takes it as one text for the title and the message.
        terms.push(match short_id_in(search_text, &known_projects) {
            Some(short_id) => format!("issue:{}", quoted(&short_id)),
            None => quoted(search_text),
        });
    }
    Some(SentryQuery {
        search_text: terms.join(" "),
        projects,
        environments: filters.values_of(FilterField::Environment).to_vec(),
        sort: listing.sort.sentry_name(),
    })
}

/// Project names once each, by name, for the project filter.
pub fn project_choices(projects: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut choices: Vec<String> = projects.into_iter().filter(|project| !project.is_empty()).collect();
    choices.sort();
    choices.dedup();
    choices
}

/// Whether a tag is about a person or a secret by its name, such as `user.email`.
pub fn is_personal_name(name: &str) -> bool {
    let name = name.to_lowercase();
    name.split(|character: char| !character.is_alphanumeric()).any(|word| {
        word == "ip"
            || word.starts_with("ipaddr")
            || [
                "user", "email", "phone", "cookie", "header", "auth", "token", "session", "query",
            ]
            .iter()
            .any(|private_word| word.contains(private_word))
    })
}

fn assigned_term(assigned_to: &[AssigneeFilter]) -> Option<String> {
    match assigned_to {
        [] => None,
        [AssigneeFilter::Unassigned] => Some("is:unassigned".to_string()),
        [assignee] => Some(format!("assigned:{}", assignee.search_value())),
        assignees => {
            let values: Vec<String> = assignees.iter().map(AssigneeFilter::search_value).collect();
            Some(format!("assigned:[{}]", values.join(", ")))
        }
    }
}

pub fn is_email(text: &str) -> bool {
    !text.starts_with('#')
        && text
            .split_once('@')
            .is_some_and(|(name, host)| !name.is_empty() && !host.is_empty())
}

fn toggle<T: PartialEq>(values: &mut Vec<T>, value: T) {
    match values.iter().position(|chosen| *chosen == value) {
        Some(position) => {
            values.remove(position);
        }
        None => values.push(value),
    }
}
