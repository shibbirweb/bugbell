use std::sync::Arc;

use gpui_kit::base::TextSelection;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FocusHandle, FontWeight, Hsla, KeyBinding,
    ListAlignment, ListOffset, ListState, Pixels, Role, SharedString, TestSupportExt as _, Window, div, list, px,
    relative,
};
use jiff::tz::TimeZone;

use crate::actions::describe_issue::grouped_digits;
use crate::actions::detail_rows::{DetailRow, EventChart, Folds, Inset, detail_rows, percent_text, stack_trace_text};
use crate::actions::filter_issues::FilterField;
use crate::actions::load_issue_details::{DetailAnswer, DetailPart, DetailQuery, EventChoice, LoadedDetails};
use crate::actions::offer_filter_values::KnownValues;
use crate::services::watcher::fetch_details;
use crate::support::errors::AppError;
use crate::ui::UiContext;
use crate::ui::theme::{SPACE_L, SPACE_M, SPACE_S};
use crate::ui::windows::sidebar::LIST_CONTEXT;

const DETAILS_CONTEXT: &str = "BugbellDetails";

/// The left column of a table line.
const NAME_WIDTH: Pixels = px(136.);

gpui_kit::actions!(bugbell, [ScrollPageUp, ScrollPageDown]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("pageup", ScrollPageUp, Some(DETAILS_CONTEXT)),
        KeyBinding::new("pagedown", ScrollPageDown, Some(DETAILS_CONTEXT)),
    ]);
}

/// Everything Sentry has about the issue on screen, read only. It holds one issue at a time, in memory only, and shows
/// every text from Sentry as plain text: no links, no markup, no images.
pub struct IssueDetailsPane {
    focus_handle: FocusHandle,
    list_state: ListState,
    details: Option<LoadedDetails>,
    folds: Folds,
    rows: Vec<DetailRow>,
    last_request_number: u64,
}

impl IssueDetailsPane {
    pub fn new(cx: &App) -> IssueDetailsPane {
        IssueDetailsPane {
            focus_handle: cx.focus_handle().tab_stop(true),
            list_state: ListState::new(0, ListAlignment::Top, px(400.)),
            details: None,
            folds: Folds::default(),
            rows: Vec::new(),
            last_request_number: 0,
        }
    }

    /// Loads the issue, unless it is the one already here.
    pub fn show_issue(&mut self, issue_id: &str, project: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_about(issue_id) {
            return;
        }
        self.leave_issue(window, cx);
        self.details = Some(LoadedDetails::new(issue_id, project));
        self.load(window, cx);
    }

    /// Forgets the issue. Answers that are still on their way are dropped.
    pub fn leave_issue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.details = None;
        self.folds.keep_sections();
        self.update_rows(window, cx);
        self.scroll_to_top();
    }

    pub fn is_about(&self, issue_id: &str) -> bool {
        self.details
            .as_ref()
            .is_some_and(|details| details.issue_id == issue_id)
    }

    /// Adds what the loaded details say about the fields that have a filter.
    pub fn remember_values(&self, known_values: &mut KnownValues) {
        let Some(details) = &self.details else {
            return;
        };
        for tag_spread in details.tag_spreads.value.iter().flatten() {
            for value_count in &tag_spread.values {
                known_values.remember_tag(&tag_spread.key, &value_count.value);
            }
        }
        for tag in details.event.value.iter().flat_map(|event| &event.tags) {
            known_values.remember_tag(&tag.name, &tag.value);
        }
        let exceptions = details.event.value.iter().flat_map(|event| &event.exceptions);
        for error_type in exceptions.filter_map(|exception| exception.title.as_deref()) {
            known_values.remember(FilterField::ErrorType, error_type);
        }
    }

    /// Loads everything for the issue, also when it is here already. The old values stay until the answers.
    pub fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(details) = &self.details {
            self.ask(details.first_queries(), window, cx);
        }
    }

    fn show_event(&mut self, event_choice: EventChoice, window: &mut Window, cx: &mut Context<Self>) {
        self.ask(vec![DetailQuery::Event(event_choice)], window, cx);
    }

    fn try_again(&mut self, part: DetailPart, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.details.as_ref().and_then(|details| details.retry_query(part));
        self.ask(query.into_iter().collect(), window, cx);
    }

    /// Sends the requests side by side, each on a background thread.
    fn ask(&mut self, queries: Vec<DetailQuery>, window: &mut Window, cx: &mut Context<Self>) {
        for query in queries {
            let Some(details) = &mut self.details else {
                return;
            };
            self.last_request_number += 1;
            let request_number = self.last_request_number;
            details.start(&query, request_number);
            let part = query.part();
            let issue_id = details.issue_id.clone();
            let project = details.project.clone();
            let context = cx.global::<UiContext>();
            let details_source = context.details_source.clone();
            let secret_store = context.services.secret_store.clone();
            let settings = context.watcher.settings().clone();
            let fetching = cx.background_spawn(async move {
                fetch_details(
                    details_source.as_ref(),
                    secret_store.as_ref(),
                    &settings,
                    &issue_id,
                    &project,
                    &query,
                )
            });
            cx.spawn_in(window, async move |pane, cx| {
                let answer = fetching.await;
                // The window may be closed by now; then there is nobody to tell.
                let _ = cx.update(|window, cx| {
                    pane.update(cx, |pane, cx| {
                        pane.receive(part, request_number, answer, window, cx);
                    })
                });
            })
            .detach();
        }
        self.update_rows(window, cx);
    }

    /// Request numbers are never used twice, so an answer for an issue the user has left matches nothing.
    fn receive(
        &mut self,
        part: DetailPart,
        request_number: u64,
        answer: Result<DetailAnswer, AppError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let event_before = self.shown_event_id();
        let Some(details) = &mut self.details else {
            return;
        };
        let next_queries = details.receive(part, request_number, answer);
        if event_before.is_some() && self.shown_event_id() != event_before {
            self.folds.keep_sections();
        }
        self.ask(next_queries, window, cx);
    }

    fn shown_event_id(&self) -> Option<Arc<str>> {
        self.details.as_ref()?.event.value.as_ref()?.id.clone()
    }

    fn toggle(&mut self, fold_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.folds.toggle(fold_id);
        self.update_rows(window, cx);
    }

    /// Lays the rows out again. Only the rows that changed are measured again, so the place in the list stays.
    fn update_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = match &self.details {
            Some(details) => detail_rows(details, &self.folds, &TimeZone::system()),
            None => Vec::new(),
        };
        cx.notify();
        if rows == self.rows {
            return;
        }
        let same_at_start = self.rows.iter().zip(&rows).take_while(|(old, new)| old == new).count();
        let shorter_count = self.rows.len().min(rows.len());
        let same_at_end = self
            .rows
            .iter()
            .rev()
            .zip(rows.iter().rev())
            .take(shorter_count - same_at_start)
            .take_while(|(old, new)| old == new)
            .count();
        let scroll_top = self.list_state.logical_scroll_top();
        let is_at_top = scroll_top.item_ix == 0 && scroll_top.offset_in_item == px(0.);
        let changed_rows = same_at_start..self.rows.len() - same_at_end;
        self.list_state
            .splice(changed_rows, rows.len() - same_at_end - same_at_start);
        // A guess for rows that were never on screen, so the scrollbar has about the right size.
        let _ = self.list_state.clone().with_uniform_item_height(px(26.));
        self.rows = rows;
        if is_at_top {
            // Otherwise the list would keep the row that was first in view, with new rows out of sight above it.
            self.scroll_to_top();
        }
        // A selection belongs to a place in the list, which may hold another text now.
        TextSelection::clear(window, cx);
    }

    fn scroll_to_top(&self) {
        self.list_state.scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: px(0.),
        });
    }

    fn scroll_page(&mut self, is_down: bool, cx: &mut Context<Self>) {
        let page_height = self.list_state.viewport_bounds().size.height * 0.9;
        self.list_state
            .scroll_by(if is_down { page_height } else { -page_height });
        cx.notify();
    }

    fn render_row(&self, position: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.rows.get(position) else {
            return div().into_any_element();
        };
        let content = match row {
            DetailRow::Section {
                fold_id,
                title,
                summary,
                is_open,
                has_copy_trace,
            } => self.render_section(fold_id, title, summary, *is_open, *has_copy_trace, position == 0, cx),
            DetailRow::Subtitle(text) => div()
                .pt(SPACE_S)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(text.clone())
                .into_any_element(),
            DetailRow::Note(text) => selectable("text", text.clone())
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
            DetailRow::Failed { part, message } => self.render_failure(*part, message, cx),
            DetailRow::Event { event_id, time } => render_event_line(event_id, time, cx),
            DetailRow::Charts(charts) => h_flex()
                .items_start()
                .gap(SPACE_L)
                .py(px(4.))
                .children(charts.iter().map(|chart| render_chart(chart, cx)))
                .into_any_element(),
            DetailRow::TagShare {
                key,
                value,
                percent,
                count,
            } => render_tag_share(key.as_deref(), value, *percent, *count, cx),
            DetailRow::Trace {
                fold_id,
                title,
                note,
                is_open,
            } => h_flex()
                .flex_wrap()
                .pt(px(4.))
                .gap_x(SPACE_S)
                .child(
                    self.fold_button(fold_id, title.into(), *is_open, cx).child(
                        div()
                            .min_w_0()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().danger)
                            .child(title.clone()),
                    ),
                )
                .children(note.clone().map(|note| {
                    selectable("trace-note", note)
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                }))
                .into_any_element(),
            DetailRow::Frame { .. } => self.render_frame_line(row, cx),
            DetailRow::Source { lines, failed_line } => render_source(lines, *failed_line, cx),
            DetailRow::Fold {
                fold_id, text, is_open, ..
            } => self
                .fold_button(fold_id, text.into(), *is_open, cx)
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(text.clone()),
                )
                .into_any_element(),
            DetailRow::Field {
                name, text, is_code, ..
            } => h_flex()
                .items_start()
                .gap(SPACE_M)
                .child(name_column(cx).child(selectable("name", name.clone()).text_color(cx.theme().muted_foreground)))
                .child(value_text("value", text, *is_code, cx).flex_1())
                .into_any_element(),
            DetailRow::Text { text, is_code, .. } => value_text("text", text, *is_code, cx).w_full().into_any_element(),
            DetailRow::ShowAll {
                fold_id,
                label,
                full_text,
                ..
            } => self.render_show_all(fold_id, label, full_text, cx),
            DetailRow::Breadcrumb {
                time,
                category,
                level,
                text,
            } => render_breadcrumb(time, category, level.as_deref(), text, cx),
            DetailRow::Activity { time, text } => h_flex()
                .items_start()
                .gap(SPACE_M)
                .pt(px(2.))
                .child(
                    name_column(cx).child(
                        selectable("time", time.clone())
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    ),
                )
                .child(selectable("activity", text.clone()).flex_1().min_w_0().text_sm())
                .into_any_element(),
        };
        div()
            .id(("detail-row", position))
            .w_full()
            .pl(inset_width(row))
            .py(px(2.))
            .pr(SPACE_L)
            .child(content)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_section(
        &self,
        fold_id: &str,
        title: &'static str,
        summary: &str,
        is_open: bool,
        has_copy_trace: bool,
        is_first: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pane = cx.entity();
        h_flex()
            .gap(SPACE_S)
            .when(!is_first, |section| {
                section
                    .mt(SPACE_S)
                    .pt(SPACE_S)
                    .border_t_1()
                    .border_color(cx.theme().border)
            })
            .child(
                self.fold_button(fold_id, title.into(), is_open, cx)
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(title)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(summary.to_string()),
            )
            .when(has_copy_trace, |section| {
                section.child(
                    Clipboard::new("copy-stack-trace")
                        .label("Copy stack trace")
                        .value_fn(move |_, cx| {
                            let event = pane
                                .read(cx)
                                .details
                                .as_ref()
                                .and_then(|details| details.event.value.as_ref());
                            event.map(stack_trace_text).unwrap_or_default().into()
                        }),
                )
            })
            .into_any_element()
    }

    fn render_failure(&self, part: DetailPart, message: &str, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .items_start()
            .gap(SPACE_S)
            .child(
                selectable("text", message.to_string())
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .text_color(cx.theme().danger),
            )
            .child(
                Button::new(("retry", part as usize))
                    .xsmall()
                    .label("Try again")
                    .on_click(cx.listener(move |this, _, window, cx| this.try_again(part, window, cx))),
            )
            .into_any_element()
    }

    /// The function folds the frame; the file beside it can be selected.
    fn render_frame_line(&self, row: &DetailRow, cx: &mut Context<Self>) -> AnyElement {
        let DetailRow::Frame {
            fold_id,
            function,
            place,
            is_in_app,
            is_open,
            can_open,
        } = row
        else {
            return div().into_any_element();
        };
        let muted_color = cx.theme().muted_foreground;
        let function_color = if *is_in_app { cx.theme().foreground } else { muted_color };
        let function_line = if *can_open {
            self.fold_button(fold_id, function.into(), *is_open, cx)
                .child(
                    code(div(), cx)
                        .min_w_0()
                        .text_color(function_color)
                        .child(function.clone()),
                )
                .into_any_element()
        } else {
            code(selectable("function", function.clone()), cx)
                .max_w_full()
                .pl(px(18.))
                .text_color(function_color)
                .into_any_element()
        };
        h_flex()
            .flex_wrap()
            .gap_x(SPACE_S)
            .child(function_line)
            .child(
                code(selectable("place", place.clone()), cx)
                    .max_w_full()
                    .text_color(muted_color),
            )
            .into_any_element()
    }

    fn render_show_all(&self, fold_id: &str, label: &str, full_text: &Arc<str>, cx: &mut Context<Self>) -> AnyElement {
        let clicked_id = fold_id.to_string();
        h_flex()
            .gap(px(4.))
            .child(
                Button::new(SharedString::from(fold_id.to_string()))
                    .xsmall()
                    .label(label.to_string())
                    .on_click(cx.listener(move |this, _, window, cx| this.toggle(&clicked_id, window, cx))),
            )
            .child(
                Clipboard::new(SharedString::from(format!("copy-{fold_id}")))
                    .tooltip("Copy the whole text")
                    .value(full_text.clone()),
            )
            .into_any_element()
    }

    /// The clickable start of a line, with an arrow that says whether it is open.
    fn fold_button(
        &self,
        fold_id: &str,
        label: SharedString,
        is_open: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + ParentElement + use<> {
        let clicked_id = fold_id.to_string();
        let hover_color = cx.theme().foreground.opacity(0.06);
        let arrow = if is_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        h_flex()
            .id(SharedString::from(fold_id.to_string()))
            .test_support()
            .role(Role::Button)
            .aria_label(label)
            .aria_expanded(is_open)
            .max_w_full()
            .gap(px(4.))
            .rounded(px(4.))
            .hover(move |style| style.bg(hover_color))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.toggle(&clicked_id, window, cx)))
            .child(
                Icon::new(arrow)
                    .xsmall()
                    .flex_shrink_0()
                    .text_color(cx.theme().muted_foreground),
            )
    }
}

impl Render for IssueDetailsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The arrow keys move through the issues from here too.
        div()
            .relative()
            .size_full()
            .key_context(LIST_CONTEXT)
            .child(
                div()
                    .id("issue-details")
                    .test_support()
                    .role(Role::Group)
                    .aria_label("Details")
                    .key_context(DETAILS_CONTEXT)
                    .track_focus(&self.focus_handle)
                    .on_action(cx.listener(|this, _: &ScrollPageUp, _, cx| this.scroll_page(false, cx)))
                    .on_action(cx.listener(|this, _: &ScrollPageDown, _, cx| this.scroll_page(true, cx)))
                    .size_full()
                    .child(
                        list(
                            self.list_state.clone(),
                            cx.processor(|this, position: usize, _, cx| this.render_row(position, cx)),
                        )
                        .size_full(),
                    ),
            )
            .vertical_scrollbar(&self.list_state)
    }
}

/// The buttons that step through the events of the issue. The tabs show them at their right end.
pub fn event_stepper(pane: &Entity<IssueDetailsPane>, cx: &App) -> impl IntoElement + use<> {
    let details = pane.read(cx).details.as_ref();
    let is_loading = details.is_some_and(|details| details.event.is_loading());
    let older_event = details.and_then(LoadedDetails::older_event);
    let newer_event = details.and_then(LoadedDetails::newer_event);
    let first_event = older_event.is_some().then_some(EventChoice::Oldest);
    let latest_event = newer_event.is_some().then_some(EventChoice::Latest);
    let step_button = |button_id: &'static str, label: &'static str, event_choice: Option<EventChoice>| {
        let pane = pane.clone();
        Button::new(button_id)
            .ghost()
            .small()
            .compact()
            .label(label)
            .disabled(is_loading || event_choice.is_none())
            .on_click(move |_, window, cx| {
                if let Some(event_choice) = event_choice.clone() {
                    pane.update(cx, |pane, cx| pane.show_event(event_choice, window, cx));
                }
            })
    };
    h_flex()
        .gap(px(2.))
        .child(step_button("event-first", "First", first_event))
        .child(step_button("event-older", "Older", older_event))
        .child(step_button("event-newer", "Newer", newer_event))
        .child(step_button("event-latest", "Latest", latest_event))
}

fn inset_width(row: &DetailRow) -> Pixels {
    let inset = match row {
        DetailRow::Fold { inset, .. }
        | DetailRow::Field { inset, .. }
        | DetailRow::Text { inset, .. }
        | DetailRow::ShowAll { inset, .. } => *inset,
        _ => Inset::None,
    };
    match inset {
        Inset::None => px(0.),
        Inset::Frame => px(18.),
        Inset::Activity => NAME_WIDTH + SPACE_M,
    }
}

/// Plain text that can be selected with the mouse and copied.
fn selectable(element_id: impl Into<ElementId>, text: impl Into<SharedString>) -> Label {
    Label::new(text).id(element_id).selectable(true)
}

fn code<T: Styled>(element: T, cx: &App) -> T {
    element
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(cx.theme().mono_font_size)
}

fn value_text(element_id: &'static str, text: &Arc<str>, is_code: bool, cx: &App) -> Label {
    let label = selectable(element_id, text.clone()).min_w_0().text_sm();
    if is_code { code(label, cx) } else { label }
}

fn name_column(cx: &App) -> Div {
    div()
        .w(NAME_WIDTH)
        .flex_shrink_0()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
}

fn render_event_line(event_id: &Arc<str>, time: &str, cx: &App) -> AnyElement {
    h_flex()
        .mt(SPACE_S)
        .pt(SPACE_S)
        .gap(SPACE_S)
        .border_t_1()
        .border_color(cx.theme().border)
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Event"))
        .child(selectable("event-time", time.to_string()).text_sm())
        .child(
            code(selectable("event-id", event_id.clone()), cx)
                .min_w_0()
                .text_color(cx.theme().muted_foreground),
        )
        .child(
            Clipboard::new("copy-event-id")
                .tooltip("Copy the event id")
                .value(event_id.clone()),
        )
        .into_any_element()
}

fn render_chart(chart: &EventChart, cx: &App) -> Div {
    let muted_color = cx.theme().muted_foreground;
    let bars = chart.bars.iter().enumerate().map(|(position, bar)| {
        let tooltip_text = SharedString::from(bar.label.clone());
        let (height, color) = if bar.count == 0 {
            (relative(0.), muted_color.opacity(0.3))
        } else {
            (relative(bar.percent as f32 / 100.), cx.theme().primary)
        };
        // The whole column takes the pointer, so a low bar has a tooltip too.
        div()
            .id((SharedString::from(chart.title), position))
            .flex_1()
            .h_full()
            .flex()
            .items_end()
            .child(div().w_full().h(height).min_h(px(2.)).rounded(px(1.)).bg(color))
            .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
    });
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(4.))
        .child(
            h_flex()
                .justify_between()
                .text_xs()
                .text_color(muted_color)
                .child(chart.title)
                .child(grouped_digits(chart.total)),
        )
        .child(h_flex().h(px(40.)).items_end().gap(px(2.)).children(bars))
}

fn render_tag_share(key: Option<&str>, value: &str, percent: u64, count: u64, cx: &App) -> AnyElement {
    let muted_color = cx.theme().muted_foreground;
    let tooltip_text = SharedString::from(format!("{} of the events", grouped_digits(count)));
    h_flex()
        .gap(SPACE_M)
        .child(name_column(cx).truncate().child(key.unwrap_or_default().to_string()))
        .child(selectable("value", value.to_string()).flex_1().min_w_0().text_sm())
        .child(
            div()
                .w(px(96.))
                .h(px(6.))
                .flex_shrink_0()
                .rounded_full()
                .bg(cx.theme().foreground.opacity(0.08))
                .child(
                    div()
                        .h_full()
                        .w(relative(percent as f32 / 100.))
                        .rounded_full()
                        .bg(cx.theme().primary),
                ),
        )
        .child(
            div()
                .id("share")
                .w(px(36.))
                .flex_shrink_0()
                .text_xs()
                .text_right()
                .text_color(muted_color)
                .child(percent_text(percent))
                .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx)),
        )
        .into_any_element()
}

fn render_source(lines: &[(u64, String)], failed_line: Option<u64>, cx: &App) -> AnyElement {
    let muted_color = cx.theme().muted_foreground;
    let failed_color = cx.theme().danger.opacity(0.12);
    let source_lines = lines.iter().enumerate().map(|(position, (line_number, line))| {
        // An empty line would have no height.
        let text = if line.is_empty() { " " } else { line.as_str() };
        h_flex()
            .items_start()
            .gap(SPACE_S)
            .px(SPACE_S)
            .when(failed_line == Some(*line_number), |source_line| {
                source_line.bg(failed_color)
            })
            .child(
                div()
                    .w(px(44.))
                    .flex_shrink_0()
                    .text_right()
                    .text_color(muted_color)
                    .child(line_number.to_string()),
            )
            .child(selectable(("line", position), text.to_string()).flex_1().min_w_0())
    });
    code(v_flex(), cx)
        .ml(px(18.))
        .py(px(4.))
        .rounded(cx.theme().radius)
        .bg(cx.theme().foreground.opacity(0.04))
        .children(source_lines)
        .into_any_element()
}

fn render_breadcrumb(time: &str, category: &str, level: Option<&str>, text: &Arc<str>, cx: &App) -> AnyElement {
    let muted_color = cx.theme().muted_foreground;
    let level_color: Hsla = match level {
        Some("fatal" | "error") => cx.theme().danger,
        Some("warning") => cx.theme().warning,
        _ => muted_color,
    };
    h_flex()
        .items_start()
        .gap(SPACE_M)
        .child(
            div()
                .w(px(56.))
                .flex_shrink_0()
                .child(selectable("time", time.to_string()).text_xs().text_color(muted_color)),
        )
        .child(
            v_flex()
                .w(px(104.))
                .flex_shrink_0()
                .child(selectable("category", category.to_string()).text_xs())
                .children(level.map(|level| selectable("level", level.to_string()).text_xs().text_color(level_color))),
        )
        .child(value_text("text", text, false, cx).flex_1())
        .into_any_element()
}
