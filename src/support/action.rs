#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    VerifyReal,
    ReproduceLocally,
    InvestigatePlan,
    Fix,
    OpenSession,
    Later,
    Ignore,
}

impl Action {
    pub fn all() -> [Action; 7] {
        [
            Action::VerifyReal,
            Action::ReproduceLocally,
            Action::InvestigatePlan,
            Action::Fix,
            Action::OpenSession,
            Action::Later,
            Action::Ignore,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Action::VerifyReal => "Verify it's real",
            Action::ReproduceLocally => "Reproduce locally",
            Action::InvestigatePlan => "Investigate and plan",
            Action::Fix => "Fix it",
            Action::OpenSession => "Just open a session",
            Action::Later => "Later",
            Action::Ignore => "Ignore",
        }
    }

    /// Launch actions open Claude Code; Later and Ignore only change the issue's status.
    pub fn is_launch(self) -> bool {
        !matches!(self, Action::Later | Action::Ignore)
    }

    /// The id of the built-in prompt template for a launch action; Later and Ignore have no template.
    pub fn template_id(self) -> Option<&'static str> {
        match self {
            Action::VerifyReal => Some("verify"),
            Action::ReproduceLocally => Some("reproduce"),
            Action::InvestigatePlan => Some("plan"),
            Action::Fix => Some("fix"),
            Action::OpenSession => Some("open"),
            Action::Later | Action::Ignore => None,
        }
    }
}
