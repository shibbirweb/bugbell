use crate::models::event_details::EventDetails;
use crate::models::issue_details::{EventAttachment, IssueDetails, SuspectCommit, TagSpread, UserFeedback};
use crate::support::errors::AppError;

/// One request for the Details tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetailQuery {
    Issue,
    Event(EventChoice),
    TagSpreads,
    Feedback,
    Attachments,
    SuspectCommits { event_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum EventChoice {
    #[default]
    Latest,
    Oldest,
    Exact(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetailAnswer {
    Issue(Box<IssueDetails>),
    Event(Box<EventDetails>),
    TagSpreads(Vec<TagSpread>),
    Feedback(Vec<UserFeedback>),
    Attachments(Vec<EventAttachment>),
    SuspectCommits(Vec<SuspectCommit>),
}

/// The parts that load, fail and are tried again on their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailPart {
    Issue,
    Event,
    TagSpreads,
    Feedback,
    Attachments,
    SuspectCommits,
}

impl DetailPart {
    /// What the part is called in a message about it.
    pub fn label(self) -> &'static str {
        match self {
            DetailPart::Issue => "the overview and the activity",
            DetailPart::Event => "the event",
            DetailPart::TagSpreads => "the spread of the tags",
            DetailPart::Feedback => "the user feedback",
            DetailPart::Attachments => "the attachments",
            DetailPart::SuspectCommits => "the suspect commits",
        }
    }
}

impl DetailQuery {
    pub fn part(&self) -> DetailPart {
        match self {
            DetailQuery::Issue => DetailPart::Issue,
            DetailQuery::Event(_) => DetailPart::Event,
            DetailQuery::TagSpreads => DetailPart::TagSpreads,
            DetailQuery::Feedback => DetailPart::Feedback,
            DetailQuery::Attachments => DetailPart::Attachments,
            DetailQuery::SuspectCommits { .. } => DetailPart::SuspectCommits,
        }
    }
}

/// A part with the number of the request it waits for. While it loads again, the value from before stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded<T> {
    pub value: Option<T>,
    pub error: Option<AppError>,
    awaited_request: Option<u64>,
}

impl<T> Default for Loaded<T> {
    fn default() -> Loaded<T> {
        Loaded {
            value: None,
            error: None,
            awaited_request: None,
        }
    }
}

impl<T> Loaded<T> {
    pub fn is_loading(&self) -> bool {
        self.awaited_request.is_some()
    }

    fn start(&mut self, request_number: u64) {
        self.error = None;
        self.awaited_request = Some(request_number);
    }

    fn receive(&mut self, value: T) {
        self.awaited_request = None;
        self.value = Some(value);
    }

    fn fail(&mut self, error: AppError) {
        self.awaited_request = None;
        self.error = Some(error);
    }
}

/// What the Details tab knows about the issue on screen. It lives in memory only and goes when the user leaves the issue
/// or closes the window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoadedDetails {
    pub issue_id: String,
    pub project: String,
    pub issue: Loaded<IssueDetails>,
    pub event: Loaded<EventDetails>,
    pub tag_spreads: Loaded<Vec<TagSpread>>,
    pub feedback: Loaded<Vec<UserFeedback>>,
    pub attachments: Loaded<Vec<EventAttachment>>,
    pub suspect_commits: Loaded<Vec<SuspectCommit>>,
    asked_event: EventChoice,
}

impl LoadedDetails {
    pub fn new(issue_id: &str, project: &str) -> LoadedDetails {
        LoadedDetails {
            issue_id: issue_id.to_string(),
            project: project.to_string(),
            ..LoadedDetails::default()
        }
    }

    /// What to ask Sentry when the tab opens and on Refresh, all at the same time. The feedback waits for the issue, which
    /// says whether there is any, and the suspect commits wait for the event.
    pub fn first_queries(&self) -> Vec<DetailQuery> {
        vec![
            DetailQuery::Issue,
            DetailQuery::Event(self.asked_event.clone()),
            DetailQuery::TagSpreads,
            DetailQuery::Attachments,
        ]
    }

    /// `None` when the failed part cannot be asked again.
    pub fn retry_query(&self, part: DetailPart) -> Option<DetailQuery> {
        Some(match part {
            DetailPart::Issue => DetailQuery::Issue,
            DetailPart::Event => DetailQuery::Event(self.asked_event.clone()),
            DetailPart::TagSpreads => DetailQuery::TagSpreads,
            DetailPart::Feedback => DetailQuery::Feedback,
            DetailPart::Attachments => DetailQuery::Attachments,
            DetailPart::SuspectCommits => self.suspect_commits_query()?,
        })
    }

    pub fn start(&mut self, query: &DetailQuery, request_number: u64) {
        match query {
            DetailQuery::Issue => self.issue.start(request_number),
            DetailQuery::Event(event_choice) => {
                self.asked_event = event_choice.clone();
                self.event.start(request_number);
            }
            DetailQuery::TagSpreads => self.tag_spreads.start(request_number),
            DetailQuery::Feedback => self.feedback.start(request_number),
            DetailQuery::Attachments => self.attachments.start(request_number),
            DetailQuery::SuspectCommits { .. } => self.suspect_commits.start(request_number),
        }
    }

    /// Takes an answer and returns what to ask next. An answer that a later request has replaced is dropped.
    pub fn receive(
        &mut self,
        part: DetailPart,
        request_number: u64,
        answer: Result<DetailAnswer, AppError>,
    ) -> Vec<DetailQuery> {
        if self.awaited_request(part) != Some(request_number) {
            return Vec::new();
        }
        match answer {
            Ok(DetailAnswer::Issue(issue)) => {
                let may_have_feedback = issue.user_report_count != Some(0);
                self.issue.receive(*issue);
                if may_have_feedback {
                    return vec![DetailQuery::Feedback];
                }
            }
            Ok(DetailAnswer::Event(event)) => {
                self.event.receive(*event);
                // Sentry keeps suspect commits for the issue, so stepping through its events does not change them.
                let is_new = self.suspect_commits.value.is_none() && !self.suspect_commits.is_loading();
                return self.suspect_commits_query().filter(|_| is_new).into_iter().collect();
            }
            Ok(DetailAnswer::TagSpreads(tag_spreads)) => self.tag_spreads.receive(tag_spreads),
            Ok(DetailAnswer::Feedback(feedback)) => self.feedback.receive(feedback),
            Ok(DetailAnswer::Attachments(attachments)) => self.attachments.receive(attachments),
            Ok(DetailAnswer::SuspectCommits(commits)) => self.suspect_commits.receive(commits),
            Err(error) => self.fail(part, error),
        }
        Vec::new()
    }

    /// The parts that failed, with the reason, in the order of the tab.
    pub fn failed_parts(&self) -> Vec<(DetailPart, &AppError)> {
        [
            (DetailPart::Issue, &self.issue.error),
            (DetailPart::TagSpreads, &self.tag_spreads.error),
            (DetailPart::Event, &self.event.error),
            (DetailPart::Feedback, &self.feedback.error),
            (DetailPart::Attachments, &self.attachments.error),
            (DetailPart::SuspectCommits, &self.suspect_commits.error),
        ]
        .into_iter()
        .filter_map(|(part, error)| Some((part, error.as_ref()?)))
        .collect()
    }

    /// The event before or after the one on screen, `None` at the end of the row.
    pub fn older_event(&self) -> Option<EventChoice> {
        self.event
            .value
            .as_ref()?
            .previous_event_id
            .clone()
            .map(EventChoice::Exact)
    }

    pub fn newer_event(&self) -> Option<EventChoice> {
        self.event.value.as_ref()?.next_event_id.clone().map(EventChoice::Exact)
    }

    fn suspect_commits_query(&self) -> Option<DetailQuery> {
        let event_id = self.event.value.as_ref()?.id.as_ref()?.to_string();
        Some(DetailQuery::SuspectCommits { event_id })
    }

    fn awaited_request(&self, part: DetailPart) -> Option<u64> {
        match part {
            DetailPart::Issue => self.issue.awaited_request,
            DetailPart::Event => self.event.awaited_request,
            DetailPart::TagSpreads => self.tag_spreads.awaited_request,
            DetailPart::Feedback => self.feedback.awaited_request,
            DetailPart::Attachments => self.attachments.awaited_request,
            DetailPart::SuspectCommits => self.suspect_commits.awaited_request,
        }
    }

    fn fail(&mut self, part: DetailPart, error: AppError) {
        match part {
            DetailPart::Issue => self.issue.fail(error),
            DetailPart::Event => self.event.fail(error),
            DetailPart::TagSpreads => self.tag_spreads.fail(error),
            DetailPart::Feedback => self.feedback.fail(error),
            DetailPart::Attachments => self.attachments.fail(error),
            DetailPart::SuspectCommits => self.suspect_commits.fail(error),
        }
    }
}
