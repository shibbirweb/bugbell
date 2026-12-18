/// The part of a view the Issue window lists: the first `shown_count` issues, with `left_count` behind Show more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssuePage {
    pub shown_count: usize,
    pub left_count: usize,
}

/// The page that lists up to `shown_limit` of `issue_count` issues.
pub fn issue_page(issue_count: usize, shown_limit: usize) -> IssuePage {
    let shown_count = issue_count.min(shown_limit);
    IssuePage {
        shown_count,
        left_count: issue_count - shown_count,
    }
}

/// The limit after Show more: one more load after the `shown_count` issues already listed.
pub fn next_shown_limit(shown_count: usize, issues_per_load: usize) -> usize {
    shown_count + issues_per_load
}

/// The Show more button's text, or an empty text when nothing is left and the button is hidden.
pub fn show_more_text(page: IssuePage) -> String {
    if page.left_count == 0 {
        return String::new();
    }
    format!("Show more ({} left)", page.left_count)
}
