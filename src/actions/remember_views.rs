use serde::{Deserialize, Serialize};

use crate::actions::filter_issues::{IssueFilters, IssueView};
use crate::actions::sort_issues::IssueSort;

/// The filters and the sort order of each view, as `settings.json` remembers them.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IssueViews {
    #[serde(skip_serializing_if = "ViewChoices::is_default")]
    pub new: ViewChoices,
    #[serde(skip_serializing_if = "ViewChoices::is_default")]
    pub mine: ViewChoices,
    #[serde(skip_serializing_if = "ViewChoices::is_default")]
    pub everyone: ViewChoices,
    #[serde(skip_serializing_if = "ViewChoices::is_default")]
    pub resolved: ViewChoices,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewChoices {
    pub filters: IssueFilters,
    pub sort: IssueSort,
}

impl IssueViews {
    pub fn choices(&self, view: IssueView) -> &ViewChoices {
        match view {
            IssueView::New => &self.new,
            IssueView::Mine => &self.mine,
            IssueView::Everyone => &self.everyone,
            IssueView::Resolved => &self.resolved,
        }
    }

    pub fn choices_mut(&mut self, view: IssueView) -> &mut ViewChoices {
        match view {
            IssueView::New => &mut self.new,
            IssueView::Mine => &mut self.mine,
            IssueView::Everyone => &mut self.everyone,
            IssueView::Resolved => &mut self.resolved,
        }
    }

    pub fn is_default(&self) -> bool {
        *self == IssueViews::default()
    }

    /// What may be saved, see `IssueFilters::without_people`.
    pub fn without_people(&self) -> IssueViews {
        let cleaned = |choices: &ViewChoices| ViewChoices {
            filters: choices.filters.without_people(),
            sort: choices.sort,
        };
        IssueViews {
            new: cleaned(&self.new),
            mine: cleaned(&self.mine),
            everyone: cleaned(&self.everyone),
            resolved: cleaned(&self.resolved),
        }
    }
}

impl ViewChoices {
    fn is_default(&self) -> bool {
        *self == ViewChoices::default()
    }
}
