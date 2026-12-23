use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, IndexPath, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Entity, FocusHandle, FontWeight, Hsla, Image, ImageFormat, KeyBinding,
    Role, SharedString, Subscription, TestSupportExt as _, Window, div, img, px, size,
};
use jiff::tz::TimeZone;

use crate::actions::build_prompt::{append_note, uses_latest_event};
use crate::actions::describe_issue::{activity_text, clock_time, events_text, full_time, time_ago};
use crate::actions::filter_issues::{
    AssigneeFilter, IssueFilters, IssueListing, ListingScope, assignee_choices, project_choices, remember_assignees,
};
use crate::actions::list_sentry_issues::{ListedIssue, SentryList, tracked_issue};
use crate::actions::load_latest_event::LatestEvents;
use crate::actions::page_issue_list::{IssuePage, issue_page, next_shown_limit, show_more_text};
use crate::actions::take_issue_action::find_repo_path;
use crate::config::settings::{OpenClaudeIn, Settings};
use crate::config::templates::{PromptTemplate, Templates};
use crate::models::event::Event;
use crate::models::issue::{Assignee, Issue, IssueRecord, IssueStatus, Priority, SentryStatus};
use crate::services::sentry::IssuePage as SentryPage;
use crate::services::watcher::{fetch_issue, fetch_issue_page, fetch_latest_event};
use crate::support::action::Action;
use crate::support::errors::AppError;
use crate::ui::theme::{SPACE_L, SPACE_M, SPACE_S, SPACE_XL};
use crate::ui::windows::badge::{accent_badge, badge};
use crate::ui::windows::issue_details::{IssueDetailsPane, event_stepper};
use crate::ui::windows::sidebar::{SelectNext, SelectPrevious, SidebarList, list_row, sidebar};
use crate::ui::windows::status::{Status, Tone};
use crate::ui::windows::text_editor::text_editor;
use crate::ui::windows::{CloseWindow, WINDOW_CONTEXT, WindowKind, settings, show};
use crate::ui::{UiContext, unix_now};

gpui_kit::actions!(bugbell, [ShowPrompt, ShowDetails]);

pub fn bind_keys(cx: &mut App) {
    let (prompt_shortcut, details_shortcut) = if cfg!(target_os = "macos") {
        ("cmd-1", "cmd-2")
    } else {
        ("ctrl-1", "ctrl-2")
    };
    cx.bind_keys([
        KeyBinding::new(prompt_shortcut, ShowPrompt, Some(WINDOW_CONTEXT)),
        KeyBinding::new(details_shortcut, ShowDetails, Some(WINDOW_CONTEXT)),
    ]);
}

/// The issues on the left and, for the shown one, the prompt to start Claude Code with. Every button acts on
/// `shown_issue`, never on a row number.
pub struct IssueWindow {
    focus_handle: FocusHandle,
    issue_list: SidebarList,
    view: IssueView,
    shown_limit: usize,
    page: IssuePage,
    sentry_list: SentryList,
    sentry_list_settings: Settings,
    /// What the user chose. `active_filters` gives the part that applies in the current view.
    filters: IssueFilters,
    offered_projects: Vec<String>,
    project_choice: Entity<SelectState<Vec<FilterChoice<Option<String>>>>>,
    known_assignees: Vec<Assignee>,
    assignee_choice: Entity<SelectState<Vec<FilterChoice<AssigneeFilter>>>>,
    listed_issues: Vec<ListedIssue>,
    shown_issue: Option<ListedIssue>,
    templates: Templates,
    template_choice: Entity<SelectState<Vec<TemplateChoice>>>,
    prompt_text: Entity<TextareaState>,
    /// The prompt as Bugbell filled it. The user edited the prompt when its text is another one.
    filled_prompt: SharedString,
    latest_events: LatestEvents,
    /// The shown issue's replay opens as soon as its event is here.
    is_replay_wanted: bool,
    refreshing_issues: HashSet<String>,
    refreshed_at: HashMap<String, i64>,
    note_text: Entity<InputState>,
    tab: IssueTab,
    details: Entity<IssueDetailsPane>,
    logo: Arc<Image>,
    status: Option<Status>,
    _subscriptions: Vec<Subscription>,
}

/// What the right side shows for the issue. The header and the start buttons stay for both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IssueTab {
    Prompt,
    Details,
}

/// New and Mine come from the state file. Everyone and Resolved are read from Sentry, only when the user asks for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IssueView {
    New,
    Mine,
    Everyone,
    Resolved,
}

impl IssueView {
    fn is_from_sentry(self) -> bool {
        matches!(self, IssueView::Everyone | IssueView::Resolved)
    }
}

/// One entry of a filter's list.
#[derive(Clone)]
struct FilterChoice<T> {
    name: SharedString,
    filter: T,
}

impl<T: Clone + PartialEq + 'static> SelectItem for FilterChoice<T> {
    type Value = T;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn value(&self) -> &T {
        &self.filter
    }
}

/// One entry of the Action list. Two templates may share a name, so the choice is known by the template's id.
#[derive(Clone)]
struct TemplateChoice {
    template_id: String,
    name: SharedString,
}

impl SelectItem for TemplateChoice {
    type Value = String;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn value(&self) -> &String {
        &self.template_id
    }
}

pub fn open(cx: &mut App) {
    // An open window lists the issues again when the context changes, so changes made through MCP show up too.
    let _ = cx.global_mut::<UiContext>();
    show(
        WindowKind::Issues,
        size(px(1000.), px(680.)),
        size(px(920.), px(560.)),
        cx,
        |window, cx| cx.new(|cx| IssueWindow::new(window, cx)),
    );
}

impl IssueWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> IssueWindow {
        let templates = cx.global::<UiContext>().watcher.templates().clone();
        let template_choice =
            cx.new(|cx| SelectState::new(template_choices(&templates), Some(IndexPath::new(0)), window, cx));
        let assignee_choice = cx.new(|cx| SelectState::new(assignee_entries(&[]), Some(IndexPath::new(0)), window, cx));
        let project_choice = cx.new(|cx| SelectState::new(project_entries(&[]), Some(IndexPath::new(0)), window, cx));
        let prompt_text = cx.new(|cx| TextareaState::new(window, cx));
        let note_text = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Optional, goes where the prompt says {note} or at its end")
        });
        let details = cx.new(|cx| IssueDetailsPane::new(cx));
        let subscriptions = vec![
            cx.observe(&details, |_, _, cx| cx.notify()),
            cx.subscribe_in(
                &template_choice,
                window,
                |this, _, _: &SelectEvent<Vec<TemplateChoice>>, window, cx| this.refresh_prompt(window, cx),
            ),
            cx.subscribe_in(
                &assignee_choice,
                window,
                |this, _, event: &SelectEvent<Vec<FilterChoice<AssigneeFilter>>>, window, cx| {
                    let SelectEvent::Confirm(assigned_to) = event;
                    this.filters.assigned_to = assigned_to.clone().unwrap_or_default();
                    this.open_view(window, cx);
                },
            ),
            cx.subscribe_in(
                &project_choice,
                window,
                |this, _, event: &SelectEvent<Vec<FilterChoice<Option<String>>>>, window, cx| {
                    let SelectEvent::Confirm(project) = event;
                    this.filters.project = project.clone().flatten();
                    this.open_view(window, cx);
                },
            ),
            cx.subscribe_in(&note_text, window, Self::start_on_return),
            cx.observe_global_in::<UiContext>(window, Self::follow_context),
        ];
        let logo_bytes = include_bytes!("../../../resources/icons/AppIcon.iconset/icon_128x128@2x.png");
        let mut issue_window = IssueWindow {
            focus_handle: cx.focus_handle(),
            issue_list: SidebarList::new(cx),
            view: IssueView::New,
            shown_limit: issues_per_load(cx),
            page: issue_page(0, 0),
            sentry_list: SentryList::default(),
            sentry_list_settings: Settings::default(),
            filters: IssueFilters::default(),
            offered_projects: Vec::new(),
            project_choice,
            known_assignees: Vec::new(),
            assignee_choice,
            listed_issues: Vec::new(),
            shown_issue: None,
            templates,
            template_choice,
            prompt_text,
            filled_prompt: SharedString::default(),
            latest_events: LatestEvents::default(),
            is_replay_wanted: false,
            refreshing_issues: HashSet::new(),
            refreshed_at: HashMap::new(),
            note_text,
            tab: IssueTab::Prompt,
            details,
            logo: Arc::new(Image::from_bytes(ImageFormat::Png, logo_bytes.to_vec())),
            status: None,
            _subscriptions: subscriptions,
        };
        issue_window.offer_projects(false, window, cx);
        issue_window.reload(None, window, cx);
        issue_window.issue_list.focus(window, cx);
        issue_window
    }

    /// Lists the issues of the current view again and shows `keep_issue_id` when it is still listed, otherwise the
    /// first issue.
    fn reload(&mut self, keep_issue_id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.list_issues(cx);
        let kept_position = keep_issue_id.and_then(|issue_id| self.position_of(issue_id));
        let issue = self.listed_issues.get(kept_position.unwrap_or(0)).cloned();
        self.show_issue(issue, window, cx);
    }

    /// Reads the current view: New and Mine up to the shown limit, Everyone and Resolved as far as they are loaded.
    fn list_issues(&mut self, cx: &App) {
        let watcher = &cx.global::<UiContext>().watcher;
        let listed_result = match self.view {
            IssueView::New => watcher.pending_issues().map(tracked_issues),
            IssueView::Mine => watcher.assigned_issues().map(tracked_issues),
            IssueView::Everyone | IssueView::Resolved => watcher.sentry_issues(self.sentry_list.issues()),
        };
        let mut listed_issues = match listed_result {
            Ok(listed_issues) => listed_issues,
            Err(error) => {
                self.status = Some(Status::new(Tone::Error, error.to_string()));
                Vec::new()
            }
        };
        if !self.view.is_from_sentry() {
            let filters = self.active_filters();
            listed_issues.retain(|issue| filters.keeps(&issue.record));
        }
        let shown_limit = if self.view.is_from_sentry() {
            listed_issues.len()
        } else {
            self.shown_limit
        };
        self.page = issue_page(listed_issues.len(), shown_limit);
        listed_issues.truncate(self.page.shown_count);
        self.listed_issues = listed_issues;
    }

    fn show_issue(&mut self, issue: Option<ListedIssue>, window: &mut Window, cx: &mut Context<Self>) {
        self.shown_issue = issue;
        self.is_replay_wanted = false;
        self.note_text.update(cx, |note, cx| note.set_value("", window, cx));
        self.refresh_prompt(window, cx);
        self.follow_tab(window, cx);
        if self.shown_issue.is_none() {
            // The form is gone, and Escape works only while something in the window has the focus.
            self.issue_list.focus(window, cx);
        }
        cx.notify();
    }

    fn switch_tab(&mut self, tab: IssueTab, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab == tab || self.shown_issue.is_none() {
            return;
        }
        self.tab = tab;
        self.follow_tab(window, cx);
        // What had the focus may be gone, and the arrow keys go on in the list.
        self.issue_list.focus(window, cx);
        cx.notify();
    }

    /// The details are loaded only while their tab is open, and forgotten when the user moves to another issue.
    fn follow_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown_issue = self
            .shown_issue
            .as_ref()
            .map(|shown_issue| (shown_issue.issue_id.clone(), shown_issue.record.project.clone()));
        let tab = self.tab;
        self.details.update(cx, |details, cx| match shown_issue {
            Some((issue_id, project)) if tab == IssueTab::Details => {
                details.show_issue(&issue_id, &project, window, cx);
            }
            Some((issue_id, _)) if details.is_about(&issue_id) => {}
            _ => details.leave_issue(window, cx),
        });
    }

    /// Replaces the prompt with the one the chosen template gives; edits made for another template are dropped. The
    /// latest event is loaded only for a template that uses it.
    fn refresh_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = match self.build_prompt(cx) {
            Ok(prompt) => prompt,
            Err(error) => {
                self.status = Some(Status::new(Tone::Error, error.to_string()));
                String::new()
            }
        };
        self.fill_prompt(prompt, window, cx);
        if let Some(issue_id) = self.shown_issue_id()
            && self.needs_event(cx)
            && self.latest_events.start_loading(&issue_id)
        {
            self.request_event(issue_id, window, cx);
        }
    }

    /// The prompt of the shown issue for the chosen template, empty without either.
    fn build_prompt(&self, cx: &App) -> Result<String, AppError> {
        let (Some(shown_issue), Some(template)) = (&self.shown_issue, self.chosen_template(cx)) else {
            return Ok(String::new());
        };
        let watcher = &cx.global::<UiContext>().watcher;
        let event = self.latest_events.event(&shown_issue.issue_id);
        match &shown_issue.sentry_issue {
            Some(sentry_issue) => watcher.sentry_issue_preview(sentry_issue, &template.id, event),
            None => watcher.template_preview(&shown_issue.issue_id, &template.id, event),
        }
    }

    fn fill_prompt(&mut self, prompt: String, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt_text
            .update(cx, |prompt_text, cx| prompt_text.set_value(prompt, window, cx));
        self.filled_prompt = self.prompt_text.read(cx).value();
        cx.notify();
    }

    /// Fills the prompt again after new data came in, unless the user edited it. Returns whether it did.
    fn refill_unedited_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.prompt_text.read(cx).value() != self.filled_prompt {
            return false;
        }
        if let Ok(prompt) = self.build_prompt(cx)
            && prompt != self.filled_prompt.as_str()
        {
            self.fill_prompt(prompt, window, cx);
        }
        true
    }

    fn needs_event(&self, cx: &App) -> bool {
        self.chosen_template(cx)
            .is_some_and(|template| uses_latest_event(&template.body))
    }

    /// Asks Sentry for the latest event. `latest_events` must know that it is loading.
    fn request_event(&self, issue_id: String, window: &mut Window, cx: &mut Context<Self>) {
        let services = cx.global::<UiContext>().services.clone();
        let settings = cx.global::<UiContext>().watcher.settings().clone();
        let requested_id = issue_id.clone();
        let fetching = cx.background_spawn(async move {
            fetch_latest_event(
                services.issue_source.as_ref(),
                services.secret_store.as_ref(),
                &settings,
                &requested_id,
            )
        });
        cx.spawn_in(window, async move |issue_window, cx| {
            let event_result = fetching.await;
            // The window may be closed by now; then there is nobody to tell.
            let _ = cx.update(|window, cx| {
                issue_window.update(cx, |issue_window, cx| {
                    issue_window.receive_event(&issue_id, event_result, window, cx);
                })
            });
        })
        .detach();
    }

    fn receive_event(
        &mut self,
        issue_id: &str,
        event_result: Result<Event, AppError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let error = self.latest_events.receive(issue_id, event_result);
        cx.notify();
        if !self.is_shown(issue_id) {
            return;
        }
        let is_replay_wanted = std::mem::take(&mut self.is_replay_wanted);
        if let Some(error) = error {
            self.status = Some(Status::new(
                Tone::Warning,
                format!("Could not load the event details: {error}"),
            ));
            return;
        }
        let is_filled = self.refill_unedited_prompt(window, cx);
        if !is_filled && self.needs_event(cx) {
            self.status = Some(Status::new(
                Tone::Neutral,
                "The event details are loaded. Your edited prompt stays as it is.",
            ));
        }
        if is_replay_wanted {
            self.open_loaded_replay(cx);
        }
    }

    /// Opens the replay of the latest event, which is loaded first when it is not here yet.
    fn open_replay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(issue_id) = self.shown_issue_id() else {
            return;
        };
        self.status = None;
        cx.notify();
        if self.latest_events.event(&issue_id).is_some() {
            self.open_loaded_replay(cx);
            return;
        }
        self.is_replay_wanted = true;
        if self.latest_events.start_loading(&issue_id) {
            self.request_event(issue_id, window, cx);
        }
    }

    fn open_loaded_replay(&mut self, cx: &mut Context<Self>) {
        let replay_link = self.shown_issue.as_ref().and_then(|shown_issue| {
            let event = self.latest_events.event(&shown_issue.issue_id)?;
            event.replay_link(&shown_issue.record.permalink)
        });
        match replay_link {
            Some(replay_link) => self.open_link(&replay_link, cx),
            None => {
                self.status = Some(Status::new(Tone::Neutral, "No replay for the latest event."));
                cx.notify();
            }
        }
    }

    /// Loads the shown issue again, and its latest event when the prompt or the window already has it.
    fn refresh_shown_issue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(issue_id) = self.shown_issue_id() else {
            return;
        };
        if !self.refreshing_issues.insert(issue_id.clone()) {
            return;
        }
        self.status = None;
        cx.notify();
        self.details.update(cx, |details, cx| details.load(window, cx));
        let is_event_in_use = self.latest_events.event(&issue_id).is_some() || self.needs_event(cx);
        if is_event_in_use && self.latest_events.start_loading_again(&issue_id) {
            self.request_event(issue_id.clone(), window, cx);
        }
        let services = cx.global::<UiContext>().services.clone();
        let settings = cx.global::<UiContext>().watcher.settings().clone();
        let requested_id = issue_id.clone();
        let fetching = cx.background_spawn(async move {
            fetch_issue(
                services.issue_source.as_ref(),
                services.secret_store.as_ref(),
                &settings,
                &requested_id,
            )
        });
        cx.spawn_in(window, async move |issue_window, cx| {
            let issue_result = fetching.await;
            let _ = cx.update(|window, cx| {
                issue_window.update(cx, |issue_window, cx| {
                    issue_window.receive_refresh(&issue_id, issue_result, window, cx);
                })
            });
        })
        .detach();
    }

    /// Shows the refreshed issue in its row and, when it is still on screen, in the header. A failed refresh keeps the
    /// old values.
    fn receive_refresh(
        &mut self,
        issue_id: &str,
        issue_result: Result<Issue, AppError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.refreshing_issues.remove(issue_id);
        cx.notify();
        let applied = issue_result.and_then(|issue| {
            let is_own = cx.global_mut::<UiContext>().watcher.apply_refresh(&issue)?;
            Ok((issue, is_own))
        });
        let (issue, is_own) = match applied {
            Ok(applied) => applied,
            Err(error) => {
                if self.is_shown(issue_id) {
                    self.status = Some(Status::new(
                        Tone::Error,
                        format!("Could not refresh the issue: {error}"),
                    ));
                }
                return;
            }
        };
        self.refreshed_at.insert(issue.id.clone(), unix_now());
        self.sentry_list.replace(&issue);
        if self.is_shown(issue_id) {
            self.show_refreshed(&issue, is_own, cx);
            self.refill_unedited_prompt(window, cx);
        }
        self.follow_list(window, cx);
    }

    fn show_refreshed(&mut self, issue: &Issue, is_own: bool, cx: &App) {
        let Some(shown_issue) = &mut self.shown_issue else {
            return;
        };
        if let Some(news) = shown_issue.news_in(issue) {
            self.status = Some(Status::new(Tone::Neutral, news));
        }
        shown_issue.record.update_from(issue);
        // An issue that a check took off the user's list is still on screen. From now on it is shown as Sentry sent it.
        if shown_issue.sentry_issue.is_some() || !is_own {
            let watcher = &cx.global::<UiContext>().watcher;
            if let Ok(mut refreshed_issues) = watcher.sentry_issues(std::slice::from_ref(issue)) {
                self.shown_issue = refreshed_issues.pop();
            }
        }
    }

    /// Follows checks, saved settings and saved templates while the window is open. The shown issue and what the
    /// user typed for it stay, even when the issue has left the list.
    fn follow_context(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let has_new_settings = cx.global::<UiContext>().watcher.settings() != &self.sentry_list_settings;
        if self.view.is_from_sentry() && has_new_settings {
            self.sentry_list.clear();
            self.offer_projects(false, window, cx);
            self.request_first_page(window, cx);
        } else {
            self.offer_projects(true, window, cx);
        }
        self.follow_list(window, cx);
        self.follow_templates(window, cx);
        cx.notify();
    }

    fn follow_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.list_issues(cx);
        let shown_position = self
            .shown_issue
            .as_ref()
            .map(|shown_issue| self.position_of(&shown_issue.issue_id));
        match shown_position {
            Some(Some(position)) => self.shown_issue = self.listed_issues.get(position).cloned(),
            Some(None) => {}
            None => {
                if let Some(first_issue) = self.listed_issues.first().cloned() {
                    self.show_issue(Some(first_issue), window, cx);
                }
            }
        }
    }

    fn follow_templates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let templates = cx.global::<UiContext>().watcher.templates().clone();
        if templates == self.templates {
            return;
        }
        let template_before = self.chosen_template(cx);
        let choices = template_choices(&templates);
        self.templates = templates;
        self.template_choice.update(cx, |template_choice, cx| {
            template_choice.set_items(choices, window, cx);
            if template_choice.selected_value().is_none() {
                template_choice.set_selected_index(Some(IndexPath::new(0)), window, cx);
            }
        });
        if self.chosen_template(cx) != template_before {
            self.refresh_prompt(window, cx);
        }
    }

    fn switch_view(&mut self, view: IssueView, window: &mut Window, cx: &mut Context<Self>) {
        if self.view != view {
            self.view = view;
            self.open_view(window, cx);
        }
    }

    /// Starts the current view from the top. Everyone and Resolved are asked from Sentry again.
    fn open_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown_limit = issues_per_load(cx);
        self.status = None;
        self.sentry_list.clear();
        self.offer_projects(false, window, cx);
        self.request_first_page(window, cx);
        self.reload(None, window, cx);
        self.issue_list.scroll_to_row(0);
        self.issue_list.focus(window, cx);
    }

    fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filters = IssueFilters::default();
        self.assignee_choice.update(cx, |assignee_choice, cx| {
            assignee_choice.set_selected_value(&AssigneeFilter::Anyone, window, cx);
        });
        self.open_view(window, cx);
    }

    fn active_filters(&self) -> IssueFilters {
        self.filters
            .offered_in(&self.offered_projects, self.view == IssueView::Everyone)
    }

    /// Fills the project filter for the current view. `keeps_active_project` keeps the project the list is filtered by,
    /// even when its last issue just left.
    fn offer_projects(&mut self, keeps_active_project: bool, window: &mut Window, cx: &mut Context<Self>) {
        let watcher = &cx.global::<UiContext>().watcher;
        let mut projects = Vec::new();
        if self.view != IssueView::Everyone {
            let own_issues = watcher.assigned_issues().unwrap_or_default();
            projects.extend(own_issues.into_iter().map(|(_, record)| record.project));
        }
        if self.view.is_from_sentry() {
            let mappings = &watcher.settings().projects;
            projects.extend(mappings.iter().map(|mapping| mapping.sentry_project.clone()));
        }
        if self.view == IssueView::Resolved {
            let resolved_issues = self.sentry_list.issues();
            projects.extend(resolved_issues.iter().map(|issue| issue.project.clone()));
        }
        if keeps_active_project {
            projects.extend(self.active_filters().project);
        }
        let offered_projects = project_choices(projects);
        if offered_projects != self.offered_projects {
            let entries = project_entries(&offered_projects);
            self.offered_projects = offered_projects;
            self.project_choice
                .update(cx, |project_choice, cx| project_choice.set_items(entries, window, cx));
        }
        let active_project = self.active_filters().project;
        if self.project_choice.read(cx).selected_value() != Some(&active_project) {
            self.project_choice.update(cx, |project_choice, cx| {
                project_choice.set_selected_value(&active_project, window, cx);
            });
        }
    }

    /// Asks Sentry for the current view again. The listed issues stay until the answer.
    fn refresh_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.status = None;
        self.request_first_page(window, cx);
        cx.notify();
    }

    fn request_first_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sentry_list_settings = cx.global::<UiContext>().watcher.settings().clone();
        if let Some(listing) = self.sentry_listing() {
            let request_number = self.sentry_list.request_first_page();
            self.request_page(request_number, listing, None, window, cx);
        }
    }

    /// What the current view asks of Sentry; `None` when it needs nothing from there.
    fn sentry_listing(&self) -> Option<IssueListing> {
        let scope = match self.view {
            IssueView::New | IssueView::Mine => return None,
            IssueView::Everyone if self.sentry_list_settings.projects.is_empty() => return None,
            IssueView::Everyone => ListingScope::Everyone,
            IssueView::Resolved => ListingScope::Resolved,
        };
        Some(IssueListing {
            scope,
            filters: self.active_filters(),
        })
    }

    fn request_page(
        &self,
        request_number: u64,
        listing: IssueListing,
        cursor: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let services = cx.global::<UiContext>().services.clone();
        let settings = self.sentry_list_settings.clone();
        let fetching = cx.background_spawn(async move {
            fetch_issue_page(
                services.issue_source.as_ref(),
                services.secret_store.as_ref(),
                &settings,
                &listing,
                cursor.as_deref(),
            )
        });
        cx.spawn_in(window, async move |issue_window, cx| {
            let page_result = fetching.await;
            // The window may be closed by now; then there is nobody to tell.
            let _ = cx.update(|window, cx| {
                issue_window.update(cx, |issue_window, cx| {
                    issue_window.receive_page(request_number, page_result, window, cx);
                })
            });
        })
        .detach();
    }

    fn receive_page(
        &mut self,
        request_number: u64,
        page_result: Result<SentryPage, AppError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.sentry_list.receive(request_number, page_result) {
            return;
        }
        // With an empty list the error has the whole pane.
        if let Some(error) = self.sentry_list.error()
            && !self.sentry_list.issues().is_empty()
        {
            self.status = Some(Status::new(Tone::Error, error.to_string()));
        }
        remember_assignees(&mut self.known_assignees, self.sentry_list.issues());
        let entries = assignee_entries(&self.known_assignees);
        self.assignee_choice
            .update(cx, |assignee_choice, cx| assignee_choice.set_items(entries, window, cx));
        self.offer_projects(true, window, cx);
        self.follow_list(window, cx);
        cx.notify();
    }

    fn show_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view.is_from_sentry() {
            if let Some(listing) = self.sentry_listing()
                && let Some((request_number, cursor)) = self.sentry_list.request_next_page()
            {
                self.status = None;
                self.request_page(request_number, listing, Some(cursor), window, cx);
            }
            cx.notify();
            return;
        }
        self.shown_limit = next_shown_limit(self.listed_issues.len(), issues_per_load(cx));
        self.list_issues(cx);
        cx.notify();
    }

    fn select_issue(&mut self, issue_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_shown(issue_id) {
            return;
        }
        let Some(position) = self.position_of(issue_id) else {
            return;
        };
        self.status = None;
        self.issue_list.scroll_to_row(position);
        self.show_issue(self.listed_issues.get(position).cloned(), window, cx);
    }

    fn select_next(&mut self, _: &SelectNext, window: &mut Window, cx: &mut Context<Self>) {
        let next_position = self.shown_position().map_or(0, |position| position + 1);
        self.select_position(next_position, window, cx);
    }

    fn select_previous(&mut self, _: &SelectPrevious, window: &mut Window, cx: &mut Context<Self>) {
        let previous_position = self.shown_position().map_or(0, |position| position.saturating_sub(1));
        self.select_position(previous_position, window, cx);
    }

    fn select_position(&mut self, position: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(issue) = self.listed_issues.get(position).cloned() {
            self.select_issue(&issue.issue_id, window, cx);
        }
    }

    fn start_on_return(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, InputEvent::PressEnter { .. }) {
            self.launch(preferred_launch(cx), window, cx);
        }
    }

    /// Opens Claude Code with the prompt as shown (edited or not) for the chosen template.
    fn launch(&mut self, open_claude_in: OpenClaudeIn, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown_issue) = self.shown_issue.clone() else {
            return;
        };
        let Some(template) = self.chosen_template(cx) else {
            return;
        };
        let mut edited_prompt = self.prompt_text.read(cx).value();
        if edited_prompt.trim().is_empty() {
            edited_prompt = self.build_prompt(cx).unwrap_or_default().into();
        }
        let note = self.note_text.read(cx).value();
        let watcher = &mut cx.global_mut::<UiContext>().watcher;
        let result = match &shown_issue.sentry_issue {
            Some(sentry_issue) => watcher.open_sentry_issue(
                sentry_issue,
                &template.id,
                open_claude_in,
                Some(&edited_prompt),
                Some(&note),
                unix_now(),
            ),
            None => watcher.apply_template_in(
                &shown_issue.issue_id,
                &template.id,
                open_claude_in,
                Some(&edited_prompt),
                Some(&note),
                unix_now(),
            ),
        };
        let short_id = &shown_issue.record.short_id;
        let done_message = match open_claude_in {
            OpenClaudeIn::Terminal => format!("Opened Claude Code for {short_id} in a new terminal window."),
            OpenClaudeIn::ClaudeDesktop => format!(
                "Opened a new Claude Desktop session for {short_id}. Confirm the folder there, then send the prompt."
            ),
        };
        self.finish(result, &shown_issue.issue_id, done_message, window, cx);
    }

    /// Later or Ignore.
    fn change_status(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown_issue) = self.shown_issue.clone() else {
            return;
        };
        let issue_id = &shown_issue.issue_id;
        let short_id = &shown_issue.record.short_id;
        let watcher = &mut cx.global_mut::<UiContext>().watcher;
        let result = watcher.apply_action_in(issue_id, action, OpenClaudeIn::Terminal, None, None, unix_now());
        let done_message = if action == Action::Later {
            let snooze_minutes = watcher.settings().snooze_minutes;
            format!("{short_id} snoozed for {snooze_minutes} minutes.")
        } else {
            format!("{short_id} ignored.")
        };
        self.finish(result, issue_id, done_message, window, cx);
    }

    fn finish(
        &mut self,
        result: Result<(), AppError>,
        issue_id: &str,
        done_message: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = result {
            self.status = Some(Status::new(Tone::Error, error.to_string()));
            cx.notify();
            return;
        }
        let context = cx.global_mut::<UiContext>();
        if let Ok(pending_issues) = context.watcher.pending_issues() {
            context.set_pending_count(pending_issues.len());
        }
        self.reload(Some(issue_id), window, cx);
        self.status = Some(Status::new(Tone::Success, done_message));
    }

    fn copy_prompt(&mut self, cx: &mut Context<Self>) {
        let note = self.note_text.read(cx).value();
        let prompt = append_note(&self.prompt_text.read(cx).value(), Some(&note));
        cx.write_to_clipboard(ClipboardItem::new_string(prompt));
        self.status = Some(Status::new(Tone::Success, "Prompt copied."));
        cx.notify();
    }

    fn open_in_sentry(&mut self, cx: &mut Context<Self>) {
        if let Some(shown_issue) = &self.shown_issue {
            let issue_link = shown_issue.record.permalink.clone();
            self.open_link(&issue_link, cx);
        }
    }

    fn open_link(&mut self, link: &str, cx: &mut Context<Self>) {
        if let Err(error) = cx.global::<UiContext>().services.link_opener.open(link) {
            self.status = Some(Status::new(Tone::Error, error.to_string()));
            cx.notify();
        }
    }

    fn shown_issue_id(&self) -> Option<String> {
        self.shown_issue
            .as_ref()
            .map(|shown_issue| shown_issue.issue_id.clone())
    }

    fn chosen_template(&self, cx: &App) -> Option<PromptTemplate> {
        let template_choice = self.template_choice.read(cx);
        let template_id = template_choice.selected_value()?;
        self.templates.find(template_id).ok().cloned()
    }

    fn position_of(&self, issue_id: &str) -> Option<usize> {
        self.listed_issues
            .iter()
            .position(|listed_issue| listed_issue.issue_id == issue_id)
    }

    fn shown_position(&self) -> Option<usize> {
        self.shown_issue
            .as_ref()
            .and_then(|shown_issue| self.position_of(&shown_issue.issue_id))
    }

    fn is_shown(&self, issue_id: &str) -> bool {
        matches!(&self.shown_issue, Some(shown_issue) if shown_issue.issue_id == issue_id)
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = Vec::new();
        let now = unix_now();
        for issue in &self.listed_issues {
            rows.push(self.render_row(issue, now, cx));
        }
        let is_loading_more = self.sentry_list.is_loading() && !self.listed_issues.is_empty();
        let show_more_text = match self.view {
            IssueView::New | IssueView::Mine => show_more_text(self.page),
            _ if is_loading_more => "Loading...".to_string(),
            _ if self.sentry_list.has_more() => "Show more".to_string(),
            _ => String::new(),
        };
        sidebar(cx)
            .child(
                h_flex()
                    .mx(SPACE_M)
                    .mt(SPACE_M)
                    .mb(px(4.))
                    .p(px(2.))
                    .gap(px(2.))
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().foreground.opacity(0.08))
                    .child(self.render_view_button("view-new", "New", IssueView::New, cx))
                    .child(self.render_view_button("view-mine", "Mine", IssueView::Mine, cx))
                    .child(self.render_view_button("view-everyone", "Everyone", IssueView::Everyone, cx))
                    .child(self.render_view_button("view-resolved", "Resolved", IssueView::Resolved, cx)),
            )
            .child(self.render_filters(cx))
            .child(self.issue_list.render("issue-list", "Issues", rows, cx))
            .when(!show_more_text.is_empty(), |sidebar| {
                sidebar.child(
                    div().p(SPACE_M).border_t_1().border_color(cx.theme().border).child(
                        Button::new("show-more")
                            .label(show_more_text)
                            .w_full()
                            .disabled(is_loading_more)
                            .on_click(cx.listener(|this, _, window, cx| this.show_more(window, cx))),
                    ),
                )
            })
    }

    /// The one place for filters, under the view switch, with Refresh beside them in the views read from Sentry.
    fn render_filters(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let project_filter = Select::new(&self.project_choice)
            .id("project-filter")
            .accessibility_label("Project")
            .small();
        let assignee_filter = Select::new(&self.assignee_choice)
            .id("assignee-filter")
            .accessibility_label("Assigned to")
            .title_prefix("Assigned to: ")
            .small();
        let refresh_button = Button::new("refresh-issues")
            .ghost()
            .small()
            .icon(Icon::new(IconName::RefreshCw))
            .tooltip("Refresh")
            .disabled(self.sentry_list.is_loading())
            .on_click(cx.listener(|this, _, window, cx| this.refresh_view(window, cx)));
        h_flex()
            .flex_shrink_0()
            .items_start()
            .mx(SPACE_M)
            .mt(px(4.))
            .mb(px(2.))
            .gap(px(4.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(project_filter)
                    .when(self.view == IssueView::Everyone, |filters| {
                        filters.child(assignee_filter)
                    }),
            )
            .when(self.view.is_from_sentry(), |filters| filters.child(refresh_button))
    }

    /// One part of the view switch, as wide as its label needs.
    fn render_view_button(
        &self,
        button_id: &'static str,
        label: &'static str,
        view: IssueView,
        cx: &mut Context<Self>,
    ) -> Button {
        self.render_switch_button(button_id, label, self.view == view, cx)
            .flex_auto()
            .px(px(4.))
            .on_click(cx.listener(move |this, _, window, cx| this.switch_view(view, window, cx)))
    }

    /// One part of a switch between views or tabs.
    fn render_switch_button(&self, button_id: &'static str, label: &'static str, is_current: bool, cx: &App) -> Button {
        let current_color = if cx.theme().is_dark() {
            cx.theme().button_hover
        } else {
            cx.theme().group_box
        };
        Button::new(button_id)
            .ghost()
            .small()
            .label(label)
            .aria_selected(is_current)
            .when(is_current, |button| button.bg(current_color).shadow_xs())
    }

    fn render_row(&self, issue: &ListedIssue, now: i64, cx: &mut Context<Self>) -> AnyElement {
        let muted_color = cx.theme().muted_foreground;
        let record = &issue.record;
        let status = issue.status.filter(|_| self.view != IssueView::New);
        let last_seen = time_ago(record.last_seen.as_deref(), now).unwrap_or_default();
        let content = v_flex()
            .w_full()
            .gap(px(3.))
            .child(
                h_flex()
                    .gap(px(5.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted_color)
                            .child(record.short_id.clone()),
                    )
                    .children(record.priority.map(|priority| {
                        let mark_id = SharedString::from(format!("priority-{}", issue.issue_id));
                        render_priority_mark(mark_id, priority, cx)
                    }))
                    .child(div().flex_1())
                    .children(status.map(|status| status_badge(status, cx))),
            )
            .child(
                div()
                    .w_full()
                    .text_sm()
                    .line_height(px(18.))
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(record.title.clone()),
            )
            .child(row_line(record.project.clone(), issue.assignee_name(), muted_color))
            .child(row_line(events_text(record), last_seen, muted_color));
        let issue_id = issue.issue_id.as_str();
        let clicked_id = issue_id.to_string();
        list_row(
            SharedString::from(format!("issue-{issue_id}")),
            format!("{} {}", record.short_id, record.title),
            self.is_shown(issue_id),
            content,
            cx,
            cx.listener(move |this, _, window, cx| this.select_issue(&clicked_id, window, cx)),
        )
    }

    fn render_empty(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let error_text = self.sentry_list.error().map(ToString::to_string);
        let is_unmapped = self.view == IssueView::Everyone && self.sentry_list_settings.projects.is_empty();
        let filters_text = self
            .active_filters()
            .description()
            .map(|description| format!("Filtered by {description}."));
        let (title, text) = match (self.view, &error_text, &filters_text) {
            _ if is_unmapped => (
                "No mapped projects",
                "Everyone lists the issues of the projects mapped to a folder in Settings.",
            ),
            _ if self.sentry_list.is_loading() => ("Loading issues...", "Bugbell is asking Sentry."),
            (_, Some(error_text), _) => ("Could not load the issues", error_text.as_str()),
            (_, None, Some(filters_text)) => ("No issues match the filter", filters_text.as_str()),
            (IssueView::New, None, None) => ("No new issues", "Bugbell will notify you when one is assigned to you."),
            (IssueView::Mine, None, None) => (
                "No assigned issues",
                "Bugbell lists the issues assigned to you here after it checks Sentry.",
            ),
            (IssueView::Everyone, None, None) => ("No unresolved issues", "Your mapped projects have none."),
            (IssueView::Resolved, None, None) => (
                "No resolved issues",
                "Issues assigned to you that were seen in the last 90 days and are resolved show here.",
            ),
        };
        let button = if is_unmapped {
            Some(
                Button::new("open-settings")
                    .label("Open Settings")
                    .on_click(|_, _, cx| settings::open(cx)),
            )
        } else if self.sentry_list.is_loading() {
            None
        } else if error_text.is_some() {
            Some(
                Button::new("try-again")
                    .label("Try again")
                    .on_click(cx.listener(|this, _, window, cx| this.refresh_view(window, cx))),
            )
        } else if filters_text.is_some() {
            Some(
                Button::new("clear-filters")
                    .label("Clear filters")
                    .on_click(cx.listener(|this, _, window, cx| this.clear_filters(window, cx))),
            )
        } else if self.view == IssueView::New {
            Some(
                Button::new("show-mine")
                    .label("Show my issues")
                    .on_click(cx.listener(|this, _, window, cx| this.switch_view(IssueView::Mine, window, cx))),
            )
        } else {
            None
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap(SPACE_S)
            .p(SPACE_XL)
            .child(img(self.logo.clone()).size(px(96.)).mb(SPACE_S))
            .child(
                div()
                    .id("empty-title")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(title)
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .id("empty-text")
                    .test_support()
                    .role(Role::Label)
                    .aria_label(text.to_string())
                    .text_sm()
                    .text_center()
                    .text_color(cx.theme().muted_foreground)
                    .child(text.to_string()),
            )
            .children(button.map(|button| button.mt(SPACE_S)))
    }

    fn render_header(&self, issue: &ListedIssue, cx: &mut Context<Self>) -> impl IntoElement {
        let record = &issue.record;
        let muted_color = cx.theme().muted_foreground;
        let level = record.level.clone().filter(|level| !level.is_empty());
        let is_refreshing = self.refreshing_issues.contains(&issue.issue_id);
        v_flex()
            .flex_shrink_0()
            .gap(px(6.))
            .child(
                h_flex()
                    .gap(SPACE_S)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted_color)
                            .child(record.short_id.clone()),
                    )
                    .children(issue.sentry_status().map(|status| sentry_status_badge(status, cx)))
                    .children(issue.status.map(|status| status_badge(status, cx)))
                    .child(div().flex_1())
                    .children(self.render_refreshed_at(issue, cx))
                    .child(
                        Button::new("refresh-issue")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::RefreshCw))
                            .tooltip(if is_refreshing {
                                "Refreshing..."
                            } else {
                                "Refresh this issue"
                            })
                            .loading(is_refreshing)
                            .on_click(cx.listener(|this, _, window, cx| this.refresh_shown_issue(window, cx))),
                    )
                    .child(
                        Button::new("open-in-sentry")
                            .ghost()
                            .small()
                            .label("Open in Sentry")
                            .mr(px(-8.))
                            .icon(Icon::new(IconName::ExternalLink))
                            .on_click(cx.listener(|this, _, _, cx| this.open_in_sentry(cx))),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .text_lg()
                    .line_height(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_clamp(3)
                    .text_ellipsis()
                    .child(record.title.clone()),
            )
            .child(
                h_flex()
                    .gap(SPACE_S)
                    .child(badge(record.project.clone(), cx.theme().foreground.opacity(0.75)))
                    .children(level.map(|level| {
                        let level_color = level_color(&level, cx);
                        badge(capitalized(&level), level_color)
                    }))
                    .children(record.priority.map(|priority| {
                        h_flex()
                            .flex_shrink_0()
                            .gap(px(3.))
                            .text_sm()
                            .text_color(muted_color)
                            .child(render_priority_mark("priority".into(), priority, cx))
                            .child(format!("{} priority", priority.label()))
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(muted_color)
                            .child(activity_text(record)),
                    )
                    .child(
                        Button::new("open-replay")
                            .ghost()
                            .small()
                            .label("Open replay")
                            .mr(px(-8.))
                            .icon(Icon::new(IconName::Play))
                            .loading(self.is_replay_wanted)
                            .on_click(cx.listener(|this, _, window, cx| this.open_replay(window, cx))),
                    ),
            )
            .child(render_assignee_and_times(issue, cx))
    }

    /// The time of day of the last refresh, beside its button.
    fn render_refreshed_at(&self, issue: &ListedIssue, cx: &App) -> Option<impl IntoElement + use<>> {
        let refreshed_at = *self.refreshed_at.get(&issue.issue_id)?;
        let text = format!("Refreshed {}", clock_time(refreshed_at, TimeZone::system()));
        Some(
            div()
                .id("refreshed-at")
                .test_support()
                .role(Role::Label)
                .aria_label(text.clone())
                .min_w_0()
                .truncate()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(text),
        )
    }

    fn render_issue(&self, issue: &ListedIssue, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .px(SPACE_XL)
            .pt(SPACE_XL)
            .pb(if self.tab == IssueTab::Prompt { SPACE_XL } else { px(0.) })
            .gap(SPACE_M)
            .child(self.render_header(issue, cx))
            .child(self.render_tabs(cx))
            .child(match self.tab {
                IssueTab::Prompt => self.render_form(issue, cx).into_any_element(),
                IssueTab::Details => div().flex_1().min_h_0().child(self.details.clone()).into_any_element(),
            })
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .flex_shrink_0()
            .justify_between()
            .child(
                h_flex()
                    .p(px(2.))
                    .gap(px(2.))
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().foreground.opacity(0.08))
                    .child(
                        self.render_switch_button("tab-prompt", "Prompt", self.tab == IssueTab::Prompt, cx)
                            .accessibility_label("Prompt tab")
                            .tooltip_with_action("The prompt for Claude", &ShowPrompt, Some(WINDOW_CONTEXT))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.switch_tab(IssueTab::Prompt, window, cx);
                            })),
                    )
                    .child(
                        self.render_switch_button("tab-details", "Details", self.tab == IssueTab::Details, cx)
                            .accessibility_label("Details tab")
                            .tooltip_with_action("Everything Sentry has", &ShowDetails, Some(WINDOW_CONTEXT))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.switch_tab(IssueTab::Details, window, cx);
                            })),
                    ),
            )
            .when(self.tab == IssueTab::Details, |tabs| {
                tabs.child(event_stepper(&self.details, cx))
            })
    }

    fn render_form(&self, issue: &ListedIssue, cx: &mut Context<Self>) -> impl IntoElement {
        let is_event_loading = self.latest_events.is_loading(&issue.issue_id) && self.needs_event(cx);
        let prompt_hint = if is_event_loading {
            "Loading event details..."
        } else {
            "You can edit the prompt first."
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .gap(SPACE_M)
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap(SPACE_M)
                    .child(div().w(px(52.)).text_sm().child("Action"))
                    .child(
                        div().w(px(280.)).child(
                            Select::new(&self.template_choice)
                                .id("action")
                                .accessibility_label("Action"),
                        ),
                    )
                    .child(
                        div()
                            .id("prompt-hint")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(prompt_hint)
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(prompt_hint),
                    ),
            )
            .child(text_editor(&self.prompt_text, "Prompt", cx))
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap(SPACE_M)
                    .child(div().w(px(52.)).text_sm().child("Note"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.note_text).id("note").aria_label("Note")),
                    ),
            )
    }

    fn render_footer(&self, issue: Option<&ListedIssue>, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = cx.global::<UiContext>().watcher.settings();
        let mapping_warning = issue
            .map(|issue| &issue.record)
            .filter(|record| find_repo_path(settings, &record.project).is_none())
            .map(|record| {
                let error = AppError::UnmappedProject {
                    project: record.project.clone(),
                };
                Status::new(Tone::Warning, format!("{error}. Add it in Settings.")).render("mapping-warning", cx)
            });
        let status = self.status.as_ref().map(|status| status.render("issue-status", cx));
        if issue.is_none() && status.is_none() {
            return div();
        }
        v_flex()
            .flex_shrink_0()
            .gap(SPACE_S)
            .px(SPACE_XL)
            .py(SPACE_M)
            .border_t_1()
            .border_color(cx.theme().border)
            .children(mapping_warning)
            .children(status)
            .children(issue.map(|issue| self.render_buttons(issue.can_change_status(), cx)))
    }

    /// The start button of the Open Claude in setting is the primary one, at the right edge.
    fn render_buttons(&self, can_change_status: bool, cx: &mut Context<Self>) -> AnyElement {
        let terminal_button = Button::new("start-in-terminal")
            .label("Start in terminal")
            .on_click(cx.listener(|this, _, window, cx| this.launch(OpenClaudeIn::Terminal, window, cx)));
        let desktop_button = Button::new("open-in-claude-desktop")
            .label("Open in Claude Desktop")
            .on_click(cx.listener(|this, _, window, cx| this.launch(OpenClaudeIn::ClaudeDesktop, window, cx)));
        let (primary_button, secondary_button) = match preferred_launch(cx) {
            OpenClaudeIn::Terminal => (terminal_button, desktop_button),
            OpenClaudeIn::ClaudeDesktop => (desktop_button, terminal_button),
        };
        h_flex()
            .gap(SPACE_S)
            .when(can_change_status, |buttons| {
                buttons
                    .child(
                        Button::new("later")
                            .ghost()
                            .label("Later")
                            .ml(px(-10.))
                            .on_click(cx.listener(|this, _, window, cx| this.change_status(Action::Later, window, cx))),
                    )
                    .child(
                        Button::new("ignore").ghost().label("Ignore").on_click(
                            cx.listener(|this, _, window, cx| this.change_status(Action::Ignore, window, cx)),
                        ),
                    )
            })
            .child(div().flex_1())
            .child(
                Button::new("copy-prompt")
                    .label("Copy prompt")
                    .on_click(cx.listener(|this, _, _, cx| this.copy_prompt(cx))),
            )
            .child(secondary_button)
            .child(primary_button.primary())
            .into_any_element()
    }
}

impl Render for IssueWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown_issue = self.shown_issue.as_ref();
        h_flex()
            .size_full()
            .items_stretch()
            .key_context(WINDOW_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(|this, _: &ShowPrompt, window, cx| this.switch_tab(IssueTab::Prompt, window, cx)))
            .on_action(cx.listener(|this, _: &ShowDetails, window, cx| this.switch_tab(IssueTab::Details, window, cx)))
            .bg(cx.theme().group_box)
            .text_color(cx.theme().foreground)
            .child(self.render_sidebar(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(match shown_issue {
                        Some(shown_issue) => self.render_issue(shown_issue, cx).into_any_element(),
                        None => self.render_empty(cx).into_any_element(),
                    })
                    .child(self.render_footer(shown_issue, cx)),
            )
    }
}

fn template_choices(templates: &Templates) -> Vec<TemplateChoice> {
    templates
        .templates
        .iter()
        .map(|template| TemplateChoice {
            template_id: template.id.clone(),
            name: template.name.clone().into(),
        })
        .collect()
}

fn tracked_issues(issues: Vec<(String, IssueRecord)>) -> Vec<ListedIssue> {
    issues
        .iter()
        .map(|(issue_id, record)| tracked_issue(issue_id, record))
        .collect()
}

fn project_entries(offered_projects: &[String]) -> Vec<FilterChoice<Option<String>>> {
    let all_projects = FilterChoice {
        name: "All projects".into(),
        filter: None,
    };
    let projects = offered_projects.iter().map(|project| FilterChoice {
        name: project.clone().into(),
        filter: Some(project.clone()),
    });
    std::iter::once(all_projects).chain(projects).collect()
}

fn assignee_entries(known_assignees: &[Assignee]) -> Vec<FilterChoice<AssigneeFilter>> {
    assignee_choices(known_assignees)
        .into_iter()
        .map(|filter| FilterChoice {
            name: filter.label().into(),
            filter,
        })
        .collect()
}

/// A quiet line of a row with a text at each end; a text too long for its half is cut.
fn row_line(left_text: String, right_text: String, text_color: Hsla) -> impl IntoElement {
    h_flex()
        .w_full()
        .justify_between()
        .gap(SPACE_S)
        .text_xs()
        .text_color(text_color)
        .child(div().min_w_0().truncate().child(left_text))
        .child(div().min_w_0().truncate().child(right_text))
}

fn render_assignee_and_times(issue: &ListedIssue, cx: &App) -> impl IntoElement {
    let assigned_text = issue.assigned_text();
    h_flex()
        .gap(SPACE_L)
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(
            div()
                .id("assigned-to")
                .test_support()
                .role(Role::Label)
                .aria_label(assigned_text.clone())
                .min_w_0()
                .truncate()
                .child(assigned_text),
        )
        .children(render_time(
            "first-seen",
            "First seen",
            issue.record.first_seen.as_deref(),
        ))
        .children(render_time("last-seen", "Last seen", issue.record.last_seen.as_deref()))
}

/// How long ago something was, with the full date and time in the tooltip. Nothing when Sentry sent no time.
fn render_time(element_id: &'static str, label: &str, sentry_time: Option<&str>) -> Option<impl IntoElement + use<>> {
    let time_text = format!("{label} {}", time_ago(sentry_time, unix_now())?);
    let full_time: SharedString = full_time(sentry_time, TimeZone::system())?.into();
    Some(
        div()
            .id(element_id)
            .test_support()
            .role(Role::Label)
            .aria_label(format!("{time_text}, {full_time}"))
            .flex_shrink_0()
            .child(time_text)
            .tooltip(move |window, cx| Tooltip::new(full_time.clone()).build(window, cx)),
    )
}

fn issues_per_load(cx: &App) -> usize {
    let issues_per_load = cx.global::<UiContext>().watcher.settings().issues_per_load;
    usize::try_from(issues_per_load).unwrap_or(usize::MAX)
}

fn preferred_launch(cx: &App) -> OpenClaudeIn {
    cx.global::<UiContext>().watcher.settings().open_claude_in
}

fn status_badge(status: IssueStatus, cx: &App) -> AnyElement {
    match status {
        IssueStatus::Pending => accent_badge(status.label()).into_any_element(),
        IssueStatus::Snoozed => badge(status.label(), cx.theme().warning).into_any_element(),
        IssueStatus::Opened => badge(status.label(), cx.theme().info).into_any_element(),
        IssueStatus::Ignored | IssueStatus::Seen => {
            badge(status.label(), cx.theme().muted_foreground).into_any_element()
        }
    }
}

/// Says that the status is Sentry's, so it is not taken for Bugbell's own badge next to it.
fn sentry_status_badge(status: SentryStatus, cx: &App) -> AnyElement {
    let color = match status {
        SentryStatus::Resolved => cx.theme().success,
        SentryStatus::Unresolved | SentryStatus::Archived => cx.theme().foreground.opacity(0.75),
    };
    let text = format!("{} in Sentry", status.label());
    div()
        .id("sentry-status")
        .test_support()
        .role(Role::Label)
        .aria_label(text.clone())
        .flex_shrink_0()
        .child(badge(text, color))
        .into_any_element()
}

/// An arrow up, a dash or an arrow down, so the priority can be told without its colour.
fn render_priority_mark(mark_id: SharedString, priority: Priority, cx: &App) -> impl IntoElement + use<> {
    let (icon_name, color) = match priority {
        Priority::High => (IconName::ArrowUp, cx.theme().foreground),
        Priority::Medium => (IconName::Minus, cx.theme().muted_foreground),
        Priority::Low => (IconName::ArrowDown, cx.theme().muted_foreground),
    };
    let text = format!("{} priority", priority.label());
    let tooltip_text = SharedString::from(text.clone());
    div()
        .id(mark_id)
        .test_support()
        .role(Role::Label)
        .aria_label(text)
        .flex_shrink_0()
        .text_color(color)
        .child(Icon::new(icon_name).xsmall())
        .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
}

fn level_color(level: &str, cx: &App) -> Hsla {
    match level {
        "fatal" | "error" => cx.theme().danger,
        "warning" => cx.theme().warning,
        _ => cx.theme().muted_foreground,
    }
}

fn capitalized(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}
