use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, IndexPath, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Entity, FocusHandle, FontWeight, Hsla, Image, ImageFormat, SharedString,
    Subscription, Window, div, img, px, size,
};

use crate::actions::build_prompt::append_note;
use crate::actions::describe_issue::activity_text;
use crate::actions::page_issue_list::{IssuePage, issue_page, next_shown_limit, show_more_text};
use crate::actions::take_issue_action::find_repo_path;
use crate::config::settings::OpenClaudeIn;
use crate::config::templates::{PromptTemplate, Templates};
use crate::models::issue::{IssueRecord, IssueStatus};
use crate::services::opener::open_link;
use crate::support::action::Action;
use crate::support::errors::AppError;
use crate::ui::theme::{SPACE_L, SPACE_M, SPACE_S, SPACE_XL};
use crate::ui::windows::badge::{accent_badge, badge};
use crate::ui::windows::sidebar::{SelectNext, SelectPrevious, SidebarList, list_row, sidebar};
use crate::ui::windows::status::{Status, Tone};
use crate::ui::windows::text_editor::text_editor;
use crate::ui::windows::{CloseWindow, WINDOW_CONTEXT, WindowKind, show};
use crate::ui::{UiContext, unix_now};

/// The issues on the left and, for the shown one, the prompt to start Claude Code with. Every button acts on
/// `shown_issue`, never on a row number.
pub struct IssueWindow {
    focus_handle: FocusHandle,
    issue_list: SidebarList,
    is_showing_all: bool,
    shown_limit: usize,
    page: IssuePage,
    listed_issues: Vec<(String, IssueRecord)>,
    shown_issue: Option<(String, IssueRecord)>,
    templates: Templates,
    template_choice: Entity<SelectState<Vec<TemplateChoice>>>,
    prompt_text: Entity<TextareaState>,
    note_text: Entity<InputState>,
    logo: Arc<Image>,
    status: Option<Status>,
    _subscriptions: Vec<Subscription>,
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
        let prompt_text = cx.new(|cx| TextareaState::new(window, cx));
        let note_text = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Optional, goes where the prompt says {note} or at its end")
        });
        let subscriptions = vec![
            cx.subscribe_in(
                &template_choice,
                window,
                |this, _, _: &SelectEvent<Vec<TemplateChoice>>, window, cx| this.refresh_prompt(window, cx),
            ),
            cx.subscribe_in(&note_text, window, Self::start_on_return),
            cx.observe_global_in::<UiContext>(window, Self::follow_context),
        ];
        let logo_bytes = include_bytes!("../../../resources/icons/AppIcon.iconset/icon_128x128@2x.png");
        let mut issue_window = IssueWindow {
            focus_handle: cx.focus_handle(),
            issue_list: SidebarList::new(cx),
            is_showing_all: false,
            shown_limit: issues_per_load(cx),
            page: issue_page(0, 0),
            listed_issues: Vec::new(),
            shown_issue: None,
            templates,
            template_choice,
            prompt_text,
            note_text,
            logo: Arc::new(Image::from_bytes(ImageFormat::Png, logo_bytes.to_vec())),
            status: None,
            _subscriptions: subscriptions,
        };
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

    /// Reads the current view (New: the pending issues, All assigned: every assigned one) up to the shown limit.
    fn list_issues(&mut self, cx: &App) {
        let watcher = &cx.global::<UiContext>().watcher;
        let listed_result = if self.is_showing_all {
            watcher.assigned_issues()
        } else {
            watcher.pending_issues()
        };
        let mut listed_issues = match listed_result {
            Ok(listed_issues) => listed_issues,
            Err(error) => {
                self.status = Some(Status::new(Tone::Error, error.to_string()));
                Vec::new()
            }
        };
        self.page = issue_page(listed_issues.len(), self.shown_limit);
        listed_issues.truncate(self.page.shown_count);
        self.listed_issues = listed_issues;
    }

    fn show_issue(&mut self, issue: Option<(String, IssueRecord)>, window: &mut Window, cx: &mut Context<Self>) {
        self.shown_issue = issue;
        self.note_text.update(cx, |note, cx| note.set_value("", window, cx));
        self.refresh_prompt(window, cx);
        if self.shown_issue.is_none() {
            // The form is gone, and Escape works only while something in the window has the focus.
            self.issue_list.focus(window, cx);
        }
        cx.notify();
    }

    /// Replaces the prompt with the one the chosen template gives; edits made for another template are dropped.
    fn refresh_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut prompt = String::new();
        if let (Some((issue_id, _)), Some(template)) = (&self.shown_issue, self.chosen_template(cx)) {
            match cx
                .global::<UiContext>()
                .watcher
                .template_preview(issue_id, &template.id)
            {
                Ok(preview) => prompt = preview,
                Err(error) => self.status = Some(Status::new(Tone::Error, error.to_string())),
            }
        }
        self.prompt_text
            .update(cx, |prompt_text, cx| prompt_text.set_value(prompt, window, cx));
        cx.notify();
    }

    /// Follows checks, saved settings and saved templates while the window is open. The shown issue and what the
    /// user typed for it stay, even when the issue has left the list.
    fn follow_context(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.list_issues(cx);
        let shown_position = self
            .shown_issue
            .as_ref()
            .map(|(issue_id, _)| self.position_of(issue_id));
        match shown_position {
            Some(Some(position)) => self.shown_issue = self.listed_issues.get(position).cloned(),
            Some(None) => {}
            None => {
                if let Some(first_issue) = self.listed_issues.first().cloned() {
                    self.show_issue(Some(first_issue), window, cx);
                }
            }
        }
        self.follow_templates(window, cx);
        cx.notify();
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

    fn switch_view(&mut self, is_showing_all: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_showing_all == is_showing_all {
            return;
        }
        self.is_showing_all = is_showing_all;
        self.shown_limit = issues_per_load(cx);
        self.status = None;
        self.reload(None, window, cx);
        self.issue_list.scroll_to_row(0);
        self.issue_list.focus(window, cx);
    }

    fn show_more(&mut self, cx: &mut Context<Self>) {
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
        if let Some((issue_id, _)) = self.listed_issues.get(position).cloned() {
            self.select_issue(&issue_id, window, cx);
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
        let Some((issue_id, record)) = self.shown_issue.clone() else {
            return;
        };
        let Some(template) = self.chosen_template(cx) else {
            return;
        };
        let edited_prompt = self.prompt_text.read(cx).value();
        let note = self.note_text.read(cx).value();
        let result = cx.global_mut::<UiContext>().watcher.apply_template_in(
            &issue_id,
            &template.id,
            open_claude_in,
            Some(&edited_prompt),
            Some(&note),
            unix_now(),
        );
        let done_message = match open_claude_in {
            OpenClaudeIn::Terminal => format!("Opened Claude Code for {} in a new terminal window.", record.short_id),
            OpenClaudeIn::ClaudeDesktop => format!(
                "Opened a new Claude Desktop session for {}. Confirm the folder there, then send the prompt.",
                record.short_id
            ),
        };
        self.finish(result, &issue_id, done_message, window, cx);
    }

    /// Later or Ignore.
    fn change_status(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let Some((issue_id, record)) = self.shown_issue.clone() else {
            return;
        };
        let watcher = &mut cx.global_mut::<UiContext>().watcher;
        let result = watcher.apply_action_in(&issue_id, action, OpenClaudeIn::Terminal, None, None, unix_now());
        let done_message = if action == Action::Later {
            let snooze_minutes = watcher.settings().snooze_minutes;
            format!("{} snoozed for {snooze_minutes} minutes.", record.short_id)
        } else {
            format!("{} ignored.", record.short_id)
        };
        self.finish(result, &issue_id, done_message, window, cx);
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
        let Some((_, record)) = &self.shown_issue else {
            return;
        };
        if let Err(error) = open_link(&record.permalink) {
            self.status = Some(Status::new(Tone::Error, error.to_string()));
            cx.notify();
        }
    }

    fn chosen_template(&self, cx: &App) -> Option<PromptTemplate> {
        let template_choice = self.template_choice.read(cx);
        let template_id = template_choice.selected_value()?;
        self.templates.find(template_id).ok().cloned()
    }

    fn position_of(&self, issue_id: &str) -> Option<usize> {
        self.listed_issues
            .iter()
            .position(|(listed_id, _)| listed_id == issue_id)
    }

    fn shown_position(&self) -> Option<usize> {
        self.shown_issue
            .as_ref()
            .and_then(|(issue_id, _)| self.position_of(issue_id))
    }

    fn is_shown(&self, issue_id: &str) -> bool {
        matches!(&self.shown_issue, Some((shown_id, _)) if shown_id == issue_id)
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = Vec::new();
        for (issue_id, record) in &self.listed_issues {
            rows.push(self.render_row(issue_id, record, cx));
        }
        let show_more_text = show_more_text(self.page);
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
                    .child(self.render_view_button("view-new", "New", false, cx))
                    .child(self.render_view_button("view-all", "All assigned", true, cx)),
            )
            .child(self.issue_list.render("issue-list", "Issues", rows, cx))
            .when(!show_more_text.is_empty(), |sidebar| {
                sidebar.child(
                    div().p(SPACE_M).border_t_1().border_color(cx.theme().border).child(
                        Button::new("show-more")
                            .label(show_more_text)
                            .w_full()
                            .on_click(cx.listener(|this, _, _, cx| this.show_more(cx))),
                    ),
                )
            })
    }

    /// One half of the New / All assigned switch.
    fn render_view_button(
        &self,
        button_id: &'static str,
        label: &'static str,
        is_showing_all: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        let is_current = self.is_showing_all == is_showing_all;
        let current_color = if cx.theme().is_dark() {
            cx.theme().button_hover
        } else {
            cx.theme().group_box
        };
        Button::new(button_id)
            .ghost()
            .small()
            .label(label)
            .flex_1()
            .aria_selected(is_current)
            .when(is_current, |button| button.bg(current_color).shadow_xs())
            .on_click(cx.listener(move |this, _, window, cx| this.switch_view(is_showing_all, window, cx)))
    }

    fn render_row(&self, issue_id: &str, record: &IssueRecord, cx: &mut Context<Self>) -> AnyElement {
        let muted_color = cx.theme().muted_foreground;
        let content = v_flex()
            .w_full()
            .gap(px(3.))
            .child(
                h_flex()
                    .justify_between()
                    .gap(SPACE_S)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted_color)
                            .child(record.short_id.clone()),
                    )
                    .when(self.is_showing_all, |line| line.child(status_badge(record.status, cx))),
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
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_xs()
                    .text_color(muted_color)
                    .child(record.project.clone()),
            );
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
        let (title, text) = if self.is_showing_all {
            (
                "No assigned issues",
                "Bugbell lists the issues assigned to you here after it checks Sentry.",
            )
        } else {
            ("No new issues", "Bugbell will notify you when one is assigned to you.")
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap(SPACE_S)
            .p(SPACE_XL)
            .child(img(self.logo.clone()).size(px(96.)).mb(SPACE_S))
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(
                div()
                    .text_sm()
                    .text_center()
                    .text_color(cx.theme().muted_foreground)
                    .child(text),
            )
            .when(!self.is_showing_all, |empty| {
                empty.child(
                    Button::new("show-all-assigned")
                        .label("Show all assigned")
                        .mt(SPACE_S)
                        .on_click(cx.listener(|this, _, window, cx| this.switch_view(true, window, cx))),
                )
            })
    }

    fn render_header(&self, record: &IssueRecord, cx: &mut Context<Self>) -> impl IntoElement {
        let muted_color = cx.theme().muted_foreground;
        let level = record.level.clone().filter(|level| !level.is_empty());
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
                    .child(status_badge(record.status, cx))
                    .child(div().flex_1())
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
                    .child(div().text_sm().text_color(muted_color).child(activity_text(record))),
            )
    }

    fn render_form(&self, record: &IssueRecord, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .p(SPACE_XL)
            .gap(SPACE_L)
            .child(self.render_header(record, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .gap(SPACE_M)
                    .pt(SPACE_L)
                    .border_t_1()
                    .border_color(cx.theme().border)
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
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("You can edit the prompt first."),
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
                    ),
            )
    }

    fn render_footer(&self, record: Option<&IssueRecord>, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = cx.global::<UiContext>().watcher.settings();
        let mapping_warning = record
            .filter(|record| find_repo_path(settings, &record.project).is_none())
            .map(|record| {
                let error = AppError::UnmappedProject {
                    project: record.project.clone(),
                };
                Status::new(Tone::Warning, format!("{error}. Add it in Settings.")).render("mapping-warning", cx)
            });
        let status = self.status.as_ref().map(|status| status.render("issue-status", cx));
        if record.is_none() && status.is_none() {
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
            .when(record.is_some(), |footer| footer.child(self.render_buttons(cx)))
    }

    /// The start button of the Open Claude in setting is the primary one, at the right edge.
    fn render_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child(
                Button::new("later")
                    .ghost()
                    .label("Later")
                    .ml(px(-10.))
                    .on_click(cx.listener(|this, _, window, cx| this.change_status(Action::Later, window, cx))),
            )
            .child(
                Button::new("ignore")
                    .ghost()
                    .label("Ignore")
                    .on_click(cx.listener(|this, _, window, cx| this.change_status(Action::Ignore, window, cx))),
            )
            .child(div().flex_1())
            .child(
                Button::new("copy-prompt")
                    .label("Copy prompt")
                    .on_click(cx.listener(|this, _, _, cx| this.copy_prompt(cx))),
            )
            .child(secondary_button)
            .child(primary_button.primary())
    }
}

impl Render for IssueWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let record = self.shown_issue.as_ref().map(|(_, record)| record);
        h_flex()
            .size_full()
            .items_stretch()
            .key_context(WINDOW_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .bg(cx.theme().group_box)
            .text_color(cx.theme().foreground)
            .child(self.render_sidebar(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(match record {
                        Some(record) => self.render_form(record, cx).into_any_element(),
                        None => self.render_empty(cx).into_any_element(),
                    })
                    .child(self.render_footer(record, cx)),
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
        IssueStatus::Handled => badge(status.label(), cx.theme().success).into_any_element(),
        IssueStatus::Ignored => badge(status.label(), cx.theme().muted_foreground).into_any_element(),
    }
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
