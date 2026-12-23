use serde::{Deserialize, Serialize};

use crate::actions::describe_issue::seen_at;
use crate::actions::filter_issues::IssueView;
use crate::models::issue::{IssueRecord, Priority};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueSort {
    /// The order of the state file in New and Mine, the last seen first in the others.
    #[default]
    ViewOrder,
    LastSeen,
    FirstSeen,
    MostEvents,
    MostUsers,
    Priority,
}

impl IssueSort {
    /// The orders of a view, its own first. Sentry cannot sort by priority.
    pub fn offered_in(view: IssueView) -> Vec<IssueSort> {
        let mut sorts = vec![IssueSort::ViewOrder];
        if !view.is_from_sentry() {
            sorts.push(IssueSort::LastSeen);
        }
        sorts.extend([IssueSort::FirstSeen, IssueSort::MostEvents, IssueSort::MostUsers]);
        if !view.is_from_sentry() {
            sorts.push(IssueSort::Priority);
        }
        sorts
    }

    /// This order, or the view's own one where the view does not offer it.
    pub fn or_offered_in(self, view: IssueView) -> IssueSort {
        if IssueSort::offered_in(view).contains(&self) {
            self
        } else {
            IssueSort::ViewOrder
        }
    }

    pub fn label(self, view: IssueView) -> &'static str {
        match (self, view) {
            (IssueSort::ViewOrder, IssueView::New) => "Longest waiting",
            (IssueSort::ViewOrder, IssueView::Mine) => "Newest assigned",
            (IssueSort::ViewOrder | IssueSort::LastSeen, _) => "Last seen",
            (IssueSort::FirstSeen, _) => "First seen",
            (IssueSort::MostEvents, _) => "Most events",
            (IssueSort::MostUsers, _) => "Most users",
            (IssueSort::Priority, _) => "Priority",
        }
    }

    pub fn sentry_name(self) -> &'static str {
        match self {
            IssueSort::ViewOrder | IssueSort::LastSeen | IssueSort::Priority => "date",
            IssueSort::FirstSeen => "new",
            IssueSort::MostEvents => "freq",
            IssueSort::MostUsers => "user",
        }
    }
}

/// Sorts the user's own issues, the most urgent or the newest first. Issues that are equal keep their order, and those
/// without the value go to the end.
pub fn sort_issues(issues: &mut [(String, IssueRecord)], sort: IssueSort) {
    issues.sort_by_key(|(_, record)| {
        let sort_value = match sort {
            IssueSort::ViewOrder => None,
            IssueSort::LastSeen => seen_at(record.last_seen.as_deref()),
            IssueSort::FirstSeen => seen_at(record.first_seen.as_deref()),
            IssueSort::MostEvents => record.event_count.map(as_sort_value),
            IssueSort::MostUsers => record.user_count.map(as_sort_value),
            IssueSort::Priority => record.priority.map(|priority| match priority {
                Priority::High => 3,
                Priority::Medium => 2,
                Priority::Low => 1,
            }),
        };
        std::cmp::Reverse(sort_value)
    });
}

fn as_sort_value(count: u64) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}
