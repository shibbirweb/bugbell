use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, IndexPath, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Entity, FocusHandle, Focusable as _, FontWeight, Hsla, Image, ImageFormat,
    KeyBinding, Role, SharedString, Subscription, Task, TestSupportExt as _, Window, div, img, px, size,
};
use jiff::tz::TimeZone;

use crate::actions::build_prompt::{append_note, uses_latest_event};
use crate::actions::describe_issue::{activity_text, clock_time, events_text, full_time, time_ago};
use crate::actions::filter_issues::{
    ActiveFilter, FilterField, FilterKind, IssueFilters, IssueListing, IssueView, ListingScope, project_choices,
};
use crate::actions::list_sentry_issues::{ListedIssue, SentryList, tracked_issue};
use crate::actions::load_latest_event::LatestEvents;
use crate::actions::offer_filter_values::KnownValues;
use crate::actions::page_issue_list::{IssuePage, issue_page, next_shown_limit, show_more_text};
use crate::actions::quote_sentry_data::clean_line;
use crate::actions::remember_views::IssueViews;
use crate::actions::sort_issues::{IssueSort, sort_issues};
use crate::actions::summarize_issue::summarize_issue;
use crate::actions::take_issue_action::find_repo_path;
use crate::config::settings::{OpenClaudeIn, Settings};
use crate::config::templates::{PromptTemplate, Templates};
use crate::models::event::Event;
use crate::models::history::StartedSession;
use crate::models::issue::{Issue, IssueRecord, IssueStatus, Priority, SentryStatus, Substatus};
use crate::services::notifier::NotificationTarget;
use crate::services::sentry::IssuePage as SentryPage;
use crate::services::watcher::{
    fetch_environments, fetch_issue, fetch_issue_page, fetch_latest_event, fetch_own_matches,
};
use crate::support::action::Action;
use crate::support::errors::AppError;
use crate::ui::theme::{SPACE_M, SPACE_S, SPACE_XL};
use crate::ui::windows::badge::{accent_badge, badge};
use crate::ui::windows::filter_panel::{FilterChoice, FilterPanel, FilterPanelEvent};
use crate::ui::windows::issue_details::{IssueDetailsPane, event_stepper};
use crate::ui::windows::issue_history::render_history;
use crate::ui::windows::sidebar::{SelectNext, SelectPrevious, SidebarList, list_row, sidebar};
use crate::ui::windows::status::{Status, Tone};
use crate::ui::windows::text_editor::text_editor;
use crate::ui::windows::{CloseWindow, WINDOW_CONTEXT, WindowKind, settings, show, templates};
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
    /// The issues of Everyone and Resolved, or in New and Mine the ones that match a filter only Sentry can answer.
    sentry_list: SentryList,
    sentry_list_settings: Settings,
    /// The user's own issues when Sentry was asked which of them match.
    asked_issue_ids: BTreeSet<String>,
    /// What the user chose in each view. `active_filters` gives the part that applies in the current one.
    views: IssueViews,
    offered_projects: Vec<String>,
    known_values: KnownValues,
    search_text: Entity<InputState>,
    /// Lists the issues once the user stops typing. Dropping it cancels that.
    _pending_listing: Option<Task<()>>,
    sort_choice: Entity<SelectState<Vec<FilterChoice<IssueSort>>>>,
    filter_panel: Entity<FilterPanel>,
    is_filter_panel_open: bool,
    /// Sentry is asked for its environments once, when the panel opens for the first time.
    has_asked_environments: bool,
    filter_button_focus: FocusHandle,
    listed_issues: Vec<ListedIssue>,
    shown_issue: Option<ListedIssue>,
    /// When Claude was started for the shown issue, newest first.
    started_sessions: Vec<StartedSession>,
    is_history_open: bool,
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

/// Opens the window on what the notification was about.
pub fn open_from_notification(target: NotificationTarget, cx: &mut App) {
    cx.global_mut::<UiContext>().clicked_notification = Some(target);
    open(cx);
}

impl IssueWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> IssueWindow {
        let templates = cx.global::<UiContext>().watcher.templates().clone();
        let template_choice =
            cx.new(|cx| SelectState::new(template_choices(&templates), Some(IndexPath::new(0)), window, cx));
        let search_text = cx.new(|cx| InputState::new(window, cx).placeholder("Search title or short ID"));
        let sort_choice =
            cx.new(|cx| SelectState::new(sort_entries(IssueView::New), Some(IndexPath::new(0)), window, cx));
        let filter_panel = cx.new(|cx| FilterPanel::new(window, cx));
        let prompt_text = cx.new(|cx| TextareaState::new(window, cx));
        let note_text = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Optional, goes where the prompt says {note} or at its end")
        });
        let details = cx.new(|cx| IssueDetailsPane::new(cx));
        let subscriptions = vec![
            cx.observe(&details, |this, details, cx| {
                details.read(cx).remember_values(&mut this.known_values);
                this.offer_known_values(cx);
                cx.notify();
            }),
            cx.subscribe_in(
                &template_choice,
                window,
                |this, _, _: &SelectEvent<Vec<TemplateChoice>>, window, cx| this.refresh_prompt(window, cx),
            ),
            cx.subscribe_in(&search_text, window, Self::search),
            cx.subscribe_in(
                &sort_choice,
                window,
                |this, _, event: &SelectEvent<Vec<FilterChoice<IssueSort>>>, window, cx| {
                    let SelectEvent::Confirm(sort) = event;
                    this.views.choices_mut(this.view).sort = (*sort).unwrap_or_default();
                    this.list_again(window, cx);
                },
            ),
            cx.subscribe_in(&filter_panel, window, Self::follow_filter_panel),
            cx.on_release(|this, cx| this.save_views(cx)),
            cx.on_app_quit(|this, cx| {
                this.save_views(cx);
                async {}
            }),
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
            asked_issue_ids: BTreeSet::new(),
            views: cx.global::<UiContext>().watcher.settings().issue_views.clone(),
            offered_projects: Vec::new(),
            known_values: KnownValues::default(),
            search_text,
            _pending_listing: None,
            sort_choice,
            filter_panel,
            is_filter_panel_open: false,
            has_asked_environments: false,
            filter_button_focus: cx.focus_handle().tab_stop(true),
            listed_issues: Vec::new(),
            shown_issue: None,
            started_sessions: Vec::new(),
            is_history_open: false,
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
        issue_window.show_choices(window, cx);
        issue_window.request_first_page(window, cx);
        issue_window.reload(None, window, cx);
        issue_window.issue_list.focus(window, cx);
        issue_window.follow_notification(window, cx);
        issue_window
    }

    /// Shows what the user clicked in a notification: its issue, or the New view for several issues and for an issue that
    /// is gone. An issue that is already on screen stays there, with the prompt the user may have edited. The filters stay
    /// as they are: an issue they hide, or one that waits for Sentry's answer to them, is shown without its row.
    fn follow_notification(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cx.global::<UiContext>().clicked_notification.is_none() {
            return;
        }
        let target = cx.global_mut::<UiContext>().clicked_notification.take();
        let Some(NotificationTarget::Issue(issue_id)) = target else {
            self.switch_view(IssueView::New, window, cx);
            return;
        };
        let watcher = &cx.global::<UiContext>().watcher;
        let own_issues = watcher.assigned_issues().unwrap_or_default();
        let Some((_, record)) = own_issues
            .into_iter()
            .find(|(own_issue_id, _)| *own_issue_id == issue_id)
        else {
            self.switch_view(IssueView::New, window, cx);
            self.status = Some(Status::new(
                Tone::Neutral,
                "The issue from the notification is no longer on your list. It may be resolved or assigned to someone else.",
            ));
            cx.notify();
            return;
        };
        let clicked_issue = tracked_issue(&issue_id, &record);
        if self.is_shown(&issue_id) {
            if self.position_of(&issue_id).is_none() {
                self.shown_issue = Some(clicked_issue);
            }
            cx.notify();
            return;
        }
        let view = if record.status == IssueStatus::Pending {
            IssueView::New
        } else {
            IssueView::Mine
        };
        self.switch_view(view, window, cx);
        self.list_up_to(&issue_id, cx);
        if self.position_of(&issue_id).is_some() {
            self.select_issue(&issue_id, window, cx);
            return;
        }
        self.show_issue(Some(clicked_issue), window, cx);
        self.status = if self.sentry_list.is_loading() {
            None
        } else {
            Some(Status::new(
                Tone::Neutral,
                "Your search or filters hide this issue in the list.",
            ))
        };
    }

    /// Lists as many issues as it takes to have this one in the list.
    fn list_up_to(&mut self, issue_id: &str, cx: &App) {
        let shown_limit = self.shown_limit;
        self.shown_limit = usize::MAX;
        self.list_issues(cx);
        let needed_limit = self.position_of(issue_id).map_or(0, |position| position + 1);
        self.shown_limit = shown_limit.max(needed_limit);
        self.list_issues(cx);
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
            IssueView::New => watcher.pending_issues().map(|issues| self.narrow(issues)),
            IssueView::Mine => watcher.assigned_issues().map(|issues| self.narrow(issues)),
            IssueView::Everyone | IssueView::Resolved => watcher.sentry_issues(self.sentry_list.issues()),
        };
        let mut listed_issues = match listed_result {
            Ok(listed_issues) => listed_issues,
            Err(error) => {
                self.status = Some(Status::new(Tone::Error, error.to_string()));
                Vec::new()
            }
        };
        let shown_limit = if self.view.is_from_sentry() {
            listed_issues.len()
        } else {
            self.shown_limit
        };
        self.page = issue_page(listed_issues.len(), shown_limit);
        listed_issues.truncate(self.page.shown_count);
        self.listed_issues = listed_issues;
    }

    /// The user's own issues that match the filters, in the chosen order.
    fn narrow(&self, mut issues: Vec<(String, IssueRecord)>) -> Vec<ListedIssue> {
        let filters = self.active_filters();
        let now = unix_now();
        issues.retain(|(_, record)| filters.keeps(record, now));
        if filters.needs_sentry() {
            let matching_ids: HashSet<&str> = self
                .sentry_list
                .issues()
                .iter()
                .map(|issue| issue.id.as_str())
                .collect();
            issues.retain(|(issue_id, _)| matching_ids.contains(issue_id.as_str()));
        }
        sort_issues(&mut issues, self.active_sort());
        issues
            .iter()
            .map(|(issue_id, record)| tracked_issue(issue_id, record))
            .collect()
    }

    fn show_issue(&mut self, issue: Option<ListedIssue>, window: &mut Window, cx: &mut Context<Self>) {
        self.shown_issue = issue;
        self.is_history_open = false;
        self.load_history(cx);
        self.is_replay_wanted = false;
        self.note_text.update(cx, |note, cx| note.set_value("", window, cx));
        self.refresh_prompt(window, cx);
        self.follow_tab(window, cx);
        if self.shown_issue.is_none() && !self.is_narrowing(window, cx) {
            // The form is gone, and Escape works only while something in the window has the focus.
            self.issue_list.focus(window, cx);
        }
        cx.notify();
    }

    fn load_history(&mut self, cx: &App) {
        let watcher = &cx.global::<UiContext>().watcher;
        self.started_sessions = self
            .shown_issue
            .as_ref()
            .and_then(|shown_issue| watcher.started_sessions(&shown_issue.issue_id).ok())
            .unwrap_or_default();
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
        if let Ok(event) = &event_result {
            self.known_values.remember_event(event);
            self.offer_known_values(cx);
        }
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
        if self.asks_sentry() && list_settings(cx) != self.sentry_list_settings {
            self.sentry_list.clear();
            self.offer_projects(false, window, cx);
            self.request_first_page(window, cx);
        } else {
            self.offer_projects(true, window, cx);
            // A new issue shows only when Sentry says that it matches.
            let has_new_issue = !own_issue_ids(cx).is_subset(&self.asked_issue_ids);
            if !self.view.is_from_sentry() && self.asks_sentry() && has_new_issue {
                self.request_first_page(window, cx);
            }
        }
        self.follow_list(window, cx);
        self.follow_templates(window, cx);
        self.load_history(cx);
        self.follow_notification(window, cx);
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
        self._pending_listing = None;
        self.shown_limit = issues_per_load(cx);
        self.status = None;
        self.sentry_list.clear();
        self.offer_projects(false, window, cx);
        self.show_choices(window, cx);
        self.request_first_page(window, cx);
        self.reload(None, window, cx);
        self.issue_list.scroll_to_row(0);
        self.issue_list.focus(window, cx);
    }

    /// Lists the view again after a filter or the order changed. The shown issue stays when it is still listed, and so
    /// does the focus.
    fn list_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._pending_listing = None;
        self.shown_limit = issues_per_load(cx);
        self.status = None;
        self.sentry_list.clear();
        self.show_choices(window, cx);
        self.request_first_page(window, cx);
        self.list_issues(cx);
        if self.shown_position().is_none() {
            self.show_issue(self.listed_issues.first().cloned(), window, cx);
        }
        self.issue_list.scroll_to_row(0);
        cx.notify();
    }

    /// Like `list_again`, once the user has stopped typing.
    fn list_again_soon(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typing_pause = Duration::from_millis(400);
        self._pending_listing = Some(cx.spawn_in(window, async move |issue_window, cx| {
            cx.background_executor().timer(typing_pause).await;
            let _ =
                cx.update(|window, cx| issue_window.update(cx, |issue_window, cx| issue_window.list_again(window, cx)));
        }));
        cx.notify();
    }

    fn search(
        &mut self,
        search_text: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                let typed_text = search_text.read(cx).value().to_string();
                self.views.choices_mut(self.view).filters.search_text = typed_text;
                self.list_again_soon(window, cx);
            }
            InputEvent::PressEnter { .. } => self.list_again(window, cx),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn follow_filter_panel(
        &mut self,
        _: &Entity<FilterPanel>,
        event: &FilterPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            FilterPanelEvent::Changed(filters) => {
                self.set_filters(filters.clone());
                self.list_again(window, cx);
            }
            FilterPanelEvent::Typed(filters) => {
                self.set_filters(filters.clone());
                self.list_again_soon(window, cx);
            }
            FilterPanelEvent::Closed => self.close_filter_panel(window, cx),
        }
    }

    /// Takes over the panel's filters. The search box is not part of it.
    fn set_filters(&mut self, filters: IssueFilters) {
        let choices = self.views.choices_mut(self.view);
        let search_text = std::mem::take(&mut choices.filters.search_text);
        choices.filters = IssueFilters { search_text, ..filters };
    }

    fn toggle_filter_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_filter_panel_open {
            self.close_filter_panel(window, cx);
            return;
        }
        self.is_filter_panel_open = true;
        self.show_choices(window, cx);
        self.offer_known_values(cx);
        self.request_environments(cx);
        let panel_focus = self.filter_panel.focus_handle(cx);
        panel_focus.focus(window, cx);
        cx.notify();
    }

    /// Asks Sentry for the environments to pick from. When the token may not read them the user can still type one, so a
    /// failure is not worth a message.
    fn request_environments(&mut self, cx: &mut Context<Self>) {
        if self.has_asked_environments {
            return;
        }
        self.has_asked_environments = true;
        let services = cx.global::<UiContext>().services.clone();
        let settings = cx.global::<UiContext>().watcher.settings().clone();
        let fetching = cx.background_spawn(async move {
            fetch_environments(
                services.issue_source.as_ref(),
                services.secret_store.as_ref(),
                &settings,
            )
        });
        cx.spawn(async move |issue_window, cx| {
            let Ok(environments) = fetching.await else {
                return;
            };
            // The window may be closed by now; then there is nobody to tell.
            let _ = issue_window.update(cx, |issue_window, cx| {
                for environment in &environments {
                    issue_window
                        .known_values
                        .remember(FilterField::Environment, environment);
                }
                issue_window.offer_known_values(cx);
            });
        })
        .detach();
    }

    fn close_filter_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_filter_panel_open = false;
        self.filter_button_focus.focus(window, cx);
        cx.notify();
    }

    /// The keys that close the window close the filter panel first.
    fn close(&mut self, _: &CloseWindow, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_filter_panel_open {
            self.close_filter_panel(window, cx);
        } else if cx.global::<UiContext>().has_no_tray {
            // Closing the last window would quit Bugbell.
            window.minimize_window();
        } else {
            window.remove_window();
        }
    }

    fn remove_filter(&mut self, kind: &FilterKind, window: &mut Window, cx: &mut Context<Self>) {
        self.views.choices_mut(self.view).filters.remove(kind);
        self.list_again(window, cx);
        self.issue_list.focus(window, cx);
    }

    fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.views.choices_mut(self.view).filters = IssueFilters::default();
        self.list_again(window, cx);
        self.issue_list.focus(window, cx);
    }

    /// Whether the user is in the search box or the filter panel, which keep the focus while the list changes.
    fn is_narrowing(&self, window: &Window, cx: &App) -> bool {
        self.is_filter_panel_open || self.search_text.read(cx).focus_handle(cx).is_focused(window)
    }

    fn active_filters(&self) -> IssueFilters {
        let filters = &self.views.choices(self.view).filters;
        filters.offered_in(self.view, &self.offered_projects)
    }

    fn active_sort(&self) -> IssueSort {
        self.views.choices(self.view).sort.or_offered_in(self.view)
    }

    /// Whether the current list needs an answer from Sentry.
    fn asks_sentry(&self) -> bool {
        self.view.is_from_sentry() || self.active_filters().needs_sentry()
    }

    /// Puts what the user chose for the current view into the search box, the sort list and the filter panel.
    fn show_choices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.view;
        let search_text = self.views.choices(view).filters.search_text.clone();
        if self.search_text.read(cx).value().as_str() != search_text {
            self.search_text
                .update(cx, |text, cx| text.set_value(search_text, window, cx));
        }
        let sort = self.active_sort();
        self.sort_choice.update(cx, |sort_choice, cx| {
            sort_choice.set_items(sort_entries(view), window, cx);
            sort_choice.set_selected_value(&sort, window, cx);
        });
        let filters = self.active_filters();
        let offered_projects = self.offered_projects.clone();
        self.filter_panel
            .update(cx, |panel, cx| panel.show(view, filters, offered_projects, window, cx));
    }

    fn offer_known_values(&self, cx: &mut Context<Self>) {
        if self.is_filter_panel_open {
            self.filter_panel
                .update(cx, |panel, cx| panel.offer(&self.known_values, cx));
        }
    }

    /// Remembers the filters and the order of every view, without other people and without the search text.
    fn save_views(&self, cx: &mut App) {
        let context = cx.global::<UiContext>();
        let issue_views = self.views.without_people();
        if context.watcher.settings().issue_views == issue_views {
            return;
        }
        let settings = Settings {
            issue_views,
            ..context.watcher.settings().clone()
        };
        if let Err(error) = settings.save(&context.paths.config_dir) {
            eprintln!("bugbell: cannot save the filters: {error}");
            return;
        }
        cx.global_mut::<UiContext>().watcher.update_settings(settings);
    }

    /// Finds the projects to offer in the current view. `keeps_active_projects` keeps those the list is filtered by, even
    /// when their last issue just left.
    fn offer_projects(&mut self, keeps_active_projects: bool, window: &mut Window, cx: &mut Context<Self>) {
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
        if keeps_active_projects {
            let active_filters = self.active_filters();
            projects.extend(active_filters.values_of(FilterField::Project).iter().cloned());
        }
        let offered_projects = project_choices(projects);
        if offered_projects != self.offered_projects {
            self.offered_projects = offered_projects;
            self.show_choices(window, cx);
        }
    }

    /// Asks Sentry for the current view again. The listed issues stay until the answer.
    fn refresh_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.status = None;
        self.request_first_page(window, cx);
        cx.notify();
    }

    fn request_first_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sentry_list_settings = list_settings(cx);
        self.asked_issue_ids = own_issue_ids(cx);
        if let Some(listing) = self.sentry_listing() {
            let request_number = self.sentry_list.request_first_page();
            self.request_page(request_number, listing, None, window, cx);
        }
    }

    /// What the current view asks of Sentry; `None` when it needs nothing from there.
    fn sentry_listing(&self) -> Option<IssueListing> {
        let scope = match self.view {
            IssueView::New | IssueView::Mine if !self.asks_sentry() => return None,
            IssueView::New | IssueView::Mine => ListingScope::OwnMatches,
            IssueView::Everyone if self.sentry_list_settings.projects.is_empty() => return None,
            IssueView::Everyone => ListingScope::Everyone,
            IssueView::Resolved => ListingScope::Resolved,
        };
        Some(IssueListing {
            scope,
            filters: self.active_filters(),
            sort: self.active_sort(),
            known_projects: self.offered_projects.clone(),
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
            let issue_source = services.issue_source.as_ref();
            let secret_store = services.secret_store.as_ref();
            if listing.scope == ListingScope::OwnMatches {
                fetch_own_matches(issue_source, secret_store, &settings, &listing)
            } else {
                fetch_issue_page(issue_source, secret_store, &settings, &listing, cursor.as_deref())
            }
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
        self.known_values.remember_issues(self.sentry_list.issues());
        self.offer_known_values(cx);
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

    fn copy_summary(&mut self, cx: &mut Context<Self>) {
        if let Some(shown_issue) = &self.shown_issue {
            cx.write_to_clipboard(ClipboardItem::new_string(summarize_issue(shown_issue)));
            self.status = Some(Status::new(Tone::Success, "Summary copied."));
            cx.notify();
        }
    }

    fn toggle_history(&mut self, cx: &mut Context<Self>) {
        self.is_history_open = !self.is_history_open;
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
        let filters_on = self.active_filters().active();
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
            .child(self.render_search(filters_on.len(), cx))
            .child(self.render_sort(cx))
            .when(!filters_on.is_empty(), |sidebar| {
                sidebar.child(self.render_chips(filters_on, cx))
            })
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

    fn render_search(&self, filter_count: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let filter_button = Button::new("open-filters")
            .small()
            .label(match filter_count {
                0 => "Filter".to_string(),
                _ => format!("Filter ({filter_count})"),
            })
            .accessibility_label(match filter_count {
                0 => "Filters, none on".to_string(),
                _ => format!("Filters, {filter_count} on"),
            })
            .aria_expanded(self.is_filter_panel_open)
            .track_focus(&self.filter_button_focus)
            .on_click(cx.listener(|this, _, window, cx| this.toggle_filter_panel(window, cx)));
        h_flex()
            .flex_shrink_0()
            .mx(SPACE_M)
            .mt(px(4.))
            .gap(px(6.))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.search_text)
                        .id("search-issues")
                        .aria_label("Search issues")
                        .prefix(Icon::new(IconName::Search).xsmall())
                        .cleanable(true)
                        .small(),
                ),
            )
            .child(filter_button)
    }

    /// The order of the list, with Refresh beside it when the list was read from Sentry.
    fn render_sort(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let refresh_button = Button::new("refresh-issues")
            .ghost()
            .small()
            .icon(Icon::new(IconName::RefreshCw))
            .tooltip("Refresh")
            .disabled(self.sentry_list.is_loading())
            .on_click(cx.listener(|this, _, window, cx| this.refresh_view(window, cx)));
        h_flex()
            .flex_shrink_0()
            .mx(SPACE_M)
            .mt(px(6.))
            .mb(px(2.))
            .gap(px(4.))
            .child(
                div().flex_1().min_w_0().child(
                    Select::new(&self.sort_choice)
                        .id("sort-issues")
                        .accessibility_label("Sort issues")
                        .title_prefix("Sort: ")
                        .small(),
                ),
            )
            .when(self.asks_sentry(), |line| line.child(refresh_button))
    }

    /// The filters that are on, each with a cross. Many of them scroll, so the list keeps its room.
    fn render_chips(&self, filters_on: Vec<ActiveFilter>, cx: &mut Context<Self>) -> impl IntoElement {
        let chips: Vec<Button> = filters_on
            .into_iter()
            .map(|filter| {
                Button::new(SharedString::from(format!("remove-filter-{}", filter.kind.id())))
                    .xsmall()
                    .icon(Icon::new(IconName::Close))
                    .label(clean_line(&filter.text, 32))
                    .accessibility_label(format!("Remove the filter {}", filter.text))
                    .tooltip(format!("Remove {}", clean_line(&filter.text, 200)))
                    .on_click(cx.listener(move |this, _, window, cx| this.remove_filter(&filter.kind, window, cx)))
            })
            .collect();
        h_flex()
            .id("filter-chips")
            .test_support()
            .role(Role::Group)
            .aria_label("Filters that are on")
            .flex_shrink_0()
            .flex_wrap()
            // Four lines, and the top of a fifth one to show that there is more.
            .max_h(px(98.))
            .overflow_y_scroll()
            .mx(SPACE_M)
            .mt(px(6.))
            .mb(px(2.))
            .gap(px(4.))
            .children(chips)
            .child(
                Button::new("clear-all-filters")
                    .ghost()
                    .xsmall()
                    .label("Clear all")
                    .accessibility_label("Clear all filters of this view")
                    .on_click(cx.listener(|this, _, window, cx| this.clear_filters(window, cx))),
            )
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
                    .children(record.substatus.and_then(|substatus| {
                        let mark_id = SharedString::from(format!("substatus-{}", issue.issue_id));
                        render_substatus_mark(mark_id, &record.short_id, substatus, cx)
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
        let filters_text = self.active_filters().description();
        let is_refused = matches!(self.sentry_list.error(), Some(AppError::SentryQueryRefused { .. }))
            || matches!(self.sentry_list.error(), Some(AppError::SentryEnvironmentNotFound));
        let refused_text = format!(
            "{}. Your filters stay as they are. {}",
            error_text.as_deref().unwrap_or_default().trim_end_matches('.'),
            filters_text.clone().unwrap_or_default()
        );
        let (title, text) = match (self.view, &error_text, &filters_text) {
            _ if is_unmapped => (
                "No mapped projects",
                "Everyone lists the issues of the projects mapped to a folder in Settings.",
            ),
            _ if self.sentry_list.is_loading() => ("Loading issues...", "Bugbell is asking Sentry."),
            _ if is_refused && filters_text.is_some() => ("Sentry did not accept the filters", refused_text.as_str()),
            (_, Some(error_text), _) => ("Could not load the issues", error_text.as_str()),
            (_, None, Some(filters_text)) => ("No issues match the filters", filters_text.as_str()),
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
        } else if is_refused && filters_text.is_some() {
            Some(
                Button::new("change-filters")
                    .label("Change the filters")
                    .on_click(cx.listener(|this, _, window, cx| {
                        if !this.is_filter_panel_open {
                            this.toggle_filter_panel(window, cx);
                        }
                    })),
            )
        } else if error_text.is_some() {
            Some(
                Button::new("try-again")
                    .label("Try again")
                    .on_click(cx.listener(|this, _, window, cx| this.refresh_view(window, cx))),
            )
        } else if filters_text.is_some() {
            Some(
                Button::new("clear-filters")
                    .label("Clear all")
                    .accessibility_label("Clear all and show every issue")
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
                    .children(
                        record.substatus.and_then(|substatus| {
                            render_substatus_mark("substatus".into(), "This issue", substatus, cx)
                        }),
                    )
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
            .child(
                h_flex()
                    .gap(px(4.))
                    .child(div().flex_1().min_w_0().child(render_assignee_and_times(issue, cx)))
                    .child(
                        Button::new("copy-summary")
                            .ghost()
                            .small()
                            .label("Copy summary")
                            .tooltip("A short text about this issue for a teammate")
                            .mr(px(-8.))
                            .icon(Icon::new(IconName::Copy))
                            .on_click(cx.listener(|this, _, _, cx| this.copy_summary(cx))),
                    ),
            )
            .children(render_history(
                &self.started_sessions,
                self.is_history_open,
                unix_now(),
                cx.listener(|this, _, _, cx| this.toggle_history(cx)),
                cx,
            ))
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
            .relative()
            .size_full()
            .items_stretch()
            .key_context(WINDOW_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::close))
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
                    .child(self.render_footer(shown_issue, cx))
                    .when(cx.global::<UiContext>().has_no_tray, |window_side| {
                        window_side.child(render_tray_notice(cx))
                    }),
            )
            .when(self.is_filter_panel_open, |window_content| {
                window_content.child(self.filter_panel.clone())
            })
    }
}

/// Stands in for the tray menu on a desktop that shows no tray icon.
fn render_tray_notice(cx: &App) -> impl IntoElement + use<> {
    let notice = "This desktop shows no tray icon, so Bugbell runs in this window and quits when you close it. Minimize \
                  it to keep Bugbell checking.";
    h_flex()
        .flex_shrink_0()
        .gap(SPACE_S)
        .px(SPACE_XL)
        .py(SPACE_S)
        .border_t_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Status::new(Tone::Neutral, notice).render("no-tray", cx)),
        )
        .child(
            Button::new("no-tray-templates")
                .label("Prompt templates")
                .on_click(|_, _, cx| templates::open(cx)),
        )
        .child(
            Button::new("no-tray-settings")
                .label("Settings")
                .on_click(|_, _, cx| settings::open(cx)),
        )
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

fn sort_entries(view: IssueView) -> Vec<FilterChoice<IssueSort>> {
    IssueSort::offered_in(view)
        .into_iter()
        .map(|sort| FilterChoice {
            name: sort.label(view).into(),
            value: sort,
        })
        .collect()
}

/// The settings that change what a list holds, so all but the remembered filters.
fn list_settings(cx: &App) -> Settings {
    Settings {
        issue_views: IssueViews::default(),
        ..cx.global::<UiContext>().watcher.settings().clone()
    }
}

fn own_issue_ids(cx: &App) -> BTreeSet<String> {
    let own_issues = cx.global::<UiContext>().watcher.assigned_issues().unwrap_or_default();
    own_issues.into_iter().map(|(issue_id, _)| issue_id).collect()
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
        .gap(SPACE_M)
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

/// Says that the issue came back or is getting worse. Nothing for the other substatuses.
fn render_substatus_mark(
    mark_id: SharedString,
    issue_name: &str,
    substatus: Substatus,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let label = substatus.alert_label()?;
    let color = match substatus {
        Substatus::Escalating => cx.theme().danger,
        _ => cx.theme().warning,
    };
    let verb = if substatus == Substatus::Escalating { "is " } else { "" };
    Some(
        div()
            .id(mark_id)
            .test_support()
            .role(Role::Label)
            .aria_label(format!("{issue_name} {verb}{}", label.to_lowercase()))
            .flex_shrink_0()
            .child(badge(label, color)),
    )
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
