use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, IndexPath, Selectable as _, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, Role, ScrollHandle,
    SharedString, Subscription, TestSupportExt as _, Window, div, px,
};

use crate::actions::filter_issues::{
    AssigneeFilter, FilterField, FilterKind, IssueFilters, IssueView, SeenFilter, handled_label,
};
use crate::actions::offer_filter_values::KnownValues;
use crate::actions::quote_sentry_data::clean_line;
use crate::actions::search_sentry::{is_searchable, tag_key};
use crate::ui::theme::{SPACE_L, SPACE_M, SPACE_S};
use crate::ui::windows::sidebar::SIDEBAR_WIDTH;

/// The filters of the current view, beside the list they narrow. Every change shows in the list at once.
pub struct FilterPanel {
    focus_handle: FocusHandle,
    scroll_handle: ScrollHandle,
    view: IssueView,
    filters: IssueFilters,
    offered_projects: Vec<String>,
    known_values: KnownValues,
    is_more_shown: bool,
    assignee_text: Entity<InputState>,
    value_texts: Vec<(FilterField, Entity<InputState>)>,
    last_seen_choice: Entity<SelectState<Vec<FilterChoice<Option<SeenFilter>>>>>,
    first_seen_choice: Entity<SelectState<Vec<FilterChoice<Option<SeenFilter>>>>>,
    handled_choice: Entity<SelectState<Vec<FilterChoice<Option<bool>>>>>,
    events_text: Entity<InputState>,
    users_text: Entity<InputState>,
    tag_name: Entity<InputState>,
    tag_value: Entity<InputState>,
    /// What is wrong with a typed value, under the filter it was typed for.
    problem: Option<(FilterKind, &'static str)>,
    _subscriptions: Vec<Subscription>,
}

pub enum FilterPanelEvent {
    Changed(IssueFilters),
    /// Like `Changed`, while the user may still be typing.
    Typed(IssueFilters),
    Closed,
}

impl EventEmitter<FilterPanelEvent> for FilterPanel {}

impl Focusable for FilterPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// One entry of a list to choose from.
#[derive(Clone)]
pub struct FilterChoice<T> {
    pub name: SharedString,
    pub value: T,
}

impl<T: Clone + PartialEq + 'static> SelectItem for FilterChoice<T> {
    type Value = T;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn value(&self) -> &T {
        &self.value
    }
}

impl FilterPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> FilterPanel {
        let mut text_field =
            |placeholder: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let assignee_text = text_field("Name, email address or #team");
        let value_texts: Vec<(FilterField, Entity<InputState>)> = [
            (FilterField::Environment, "Such as production"),
            (FilterField::Release, "A version, or latest"),
            (FilterField::FirstRelease, "A version, or latest"),
            (FilterField::ErrorType, "Such as TypeError"),
            (FilterField::Browser, "Such as Chrome"),
            (FilterField::System, "Such as Windows"),
            (FilterField::Url, "The full address, without its query"),
            (FilterField::HttpStatus, "Such as 500"),
        ]
        .into_iter()
        .map(|(field, placeholder)| (field, text_field(placeholder)))
        .collect();
        let events_text = text_field("Any number");
        let users_text = text_field("Any number");
        let tag_name = text_field("Tag name");
        let tag_value = text_field("Value");
        let last_seen_choice = cx.new(|cx| SelectState::new(seen_choices(), Some(IndexPath::new(0)), window, cx));
        let first_seen_choice = cx.new(|cx| SelectState::new(seen_choices(), Some(IndexPath::new(0)), window, cx));
        let handled_choice = cx.new(|cx| SelectState::new(handled_choices(), Some(IndexPath::new(0)), window, cx));

        let mut subscriptions = vec![
            cx.subscribe_in(
                &assignee_text,
                window,
                |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.add_typed_assignee(window, cx),
                    _ => this.follow_typing(event, cx),
                },
            ),
            cx.subscribe(&events_text, |this, _, event: &InputEvent, cx| {
                this.read_numbers(event, cx)
            }),
            cx.subscribe(&users_text, |this, _, event: &InputEvent, cx| {
                this.read_numbers(event, cx)
            }),
            cx.subscribe_in(&tag_name, window, Self::follow_tag),
            cx.subscribe_in(&tag_value, window, Self::follow_tag),
            cx.subscribe(
                &last_seen_choice,
                |this, _, event: &SelectEvent<Vec<FilterChoice<Option<SeenFilter>>>>, cx| {
                    let SelectEvent::Confirm(last_seen) = event;
                    this.filters.last_seen = (*last_seen).flatten();
                    this.tell_change(cx);
                },
            ),
            cx.subscribe(
                &first_seen_choice,
                |this, _, event: &SelectEvent<Vec<FilterChoice<Option<SeenFilter>>>>, cx| {
                    let SelectEvent::Confirm(first_seen) = event;
                    this.filters.first_seen = (*first_seen).flatten();
                    this.tell_change(cx);
                },
            ),
            cx.subscribe(
                &handled_choice,
                |this, _, event: &SelectEvent<Vec<FilterChoice<Option<bool>>>>, cx| {
                    let SelectEvent::Confirm(is_handled) = event;
                    this.filters.is_handled = (*is_handled).flatten();
                    this.tell_change(cx);
                },
            ),
        ];
        for (field, value_text) in &value_texts {
            let field = *field;
            subscriptions.push(cx.subscribe_in(
                value_text,
                window,
                move |this, value_text, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.add_typed_value(field, value_text.clone(), window, cx),
                    _ => this.follow_typing(event, cx),
                },
            ));
        }
        FilterPanel {
            focus_handle: cx.focus_handle().tab_stop(true),
            scroll_handle: ScrollHandle::new(),
            view: IssueView::New,
            filters: IssueFilters::default(),
            offered_projects: Vec::new(),
            known_values: KnownValues::default(),
            is_more_shown: false,
            assignee_text,
            value_texts,
            last_seen_choice,
            first_seen_choice,
            handled_choice,
            events_text,
            users_text,
            tag_name,
            tag_value,
            problem: None,
            _subscriptions: subscriptions,
        }
    }

    /// Shows the filters of a view. A number the user is still typing stays as typed.
    pub fn show(
        &mut self,
        view: IssueView,
        filters: IssueFilters,
        offered_projects: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_same_view = self.view == view;
        if !is_same_view {
            self.problem = None;
        }
        self.view = view;
        self.filters = filters;
        self.offered_projects = offered_projects;
        self.is_more_shown |= self.has_more_active();
        choose(&self.last_seen_choice, self.filters.last_seen, window, cx);
        choose(&self.first_seen_choice, self.filters.first_seen, window, cx);
        choose(&self.handled_choice, self.filters.is_handled, window, cx);
        for (number_text, minimum) in [
            (&self.events_text, self.filters.events_at_least),
            (&self.users_text, self.filters.users_at_least),
        ] {
            let typed_number = typed_number(&number_text.read(cx).value());
            let is_still_typing = is_same_view && typed_number.is_err() && minimum.is_none();
            if typed_number != Ok(minimum) && !is_still_typing {
                let text = minimum.map(|minimum| minimum.to_string()).unwrap_or_default();
                number_text.update(cx, |number_text, cx| number_text.set_value(text, window, cx));
            }
        }
        cx.notify();
    }

    /// Takes over the values seen in loaded issues and events.
    pub fn offer(&mut self, known_values: &KnownValues, cx: &mut Context<Self>) {
        if self.known_values != *known_values {
            self.known_values = known_values.clone();
            cx.notify();
        }
    }

    fn tell_change(&mut self, cx: &mut Context<Self>) {
        self.problem = None;
        cx.emit(FilterPanelEvent::Changed(self.filters.clone()));
        cx.notify();
    }

    /// The offered values follow the typed text.
    fn follow_typing(&mut self, event: &InputEvent, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::Change) {
            self.problem = None;
            cx.notify();
        }
    }

    fn add_typed_value(
        &mut self,
        field: FilterField,
        value_text: Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = value_text.read(cx).value().trim().to_string();
        if value.is_empty() {
            return;
        }
        if !is_searchable(&value) {
            self.show_problem(FilterKind::Values(field), UNSEARCHABLE, cx);
            return;
        }
        value_text.update(cx, |value_text, cx| value_text.set_value("", window, cx));
        if !self.filters.values_of(field).contains(&value) {
            self.filters.toggle_value(field, &value);
        }
        self.tell_change(cx);
    }

    /// Takes an email address or a `#team` as typed, and otherwise the first name that fits.
    fn add_typed_assignee(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed_text = self.assignee_text.read(cx).value().trim().to_string();
        if typed_text.is_empty() {
            return;
        }
        let first_match = self
            .known_values
            .matching_assignees(&typed_text, &self.filters.assigned_to)
            .into_iter()
            .next();
        let Some(assignee) = first_match.or_else(|| AssigneeFilter::from_text(&typed_text)) else {
            let problem = "Nobody by that name in the loaded issues. Type the email address or #team.";
            self.show_problem(FilterKind::AssignedTo, problem, cx);
            return;
        };
        self.assignee_text
            .update(cx, |assignee_text, cx| assignee_text.set_value("", window, cx));
        if !self.filters.assigned_to.contains(&assignee) {
            self.filters.toggle_assignee(assignee);
        }
        self.tell_change(cx);
    }

    fn follow_tag(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::PressEnter { .. } => self.add_typed_tag(window, cx),
            _ => self.follow_typing(event, cx),
        }
    }

    fn add_typed_tag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.tag_name.read(cx).value().trim().to_string();
        let value = self.tag_value.read(cx).value().trim().to_string();
        let tag_kind = FilterKind::Tag(String::new());
        if name.is_empty() || value.is_empty() {
            self.show_problem(tag_kind, "Type the name and the value of the tag.", cx);
            return;
        }
        if tag_key(&name).is_none() {
            let problem = "A tag name has only letters, digits, dots, colons, dashes and underscores.";
            self.show_problem(tag_kind, problem, cx);
            return;
        }
        if !is_searchable(&value) {
            self.show_problem(tag_kind, UNSEARCHABLE, cx);
            return;
        }
        for tag_text in [&self.tag_name, &self.tag_value] {
            tag_text.update(cx, |tag_text, cx| tag_text.set_value("", window, cx));
        }
        if !self
            .filters
            .tags
            .get(&name)
            .is_some_and(|values| values.contains(&value))
        {
            self.filters.toggle_tag(&name, &value);
        }
        self.tell_change(cx);
    }

    fn read_numbers(&mut self, event: &InputEvent, cx: &mut Context<Self>) {
        if !matches!(event, InputEvent::Change | InputEvent::PressEnter { .. }) {
            return;
        }
        let events_at_least = typed_number(&self.events_text.read(cx).value());
        let users_at_least = typed_number(&self.users_text.read(cx).value());
        self.problem = if events_at_least.is_err() {
            Some((FilterKind::EventsAtLeast, "Type a whole number."))
        } else if users_at_least.is_err() {
            Some((FilterKind::UsersAtLeast, "Type a whole number."))
        } else {
            None
        };
        self.filters.events_at_least = events_at_least.unwrap_or_default();
        self.filters.users_at_least = users_at_least.unwrap_or_default();
        cx.emit(FilterPanelEvent::Typed(self.filters.clone()));
        cx.notify();
    }

    fn show_problem(&mut self, kind: FilterKind, problem: &'static str, cx: &mut Context<Self>) {
        self.problem = Some((kind, problem));
        cx.notify();
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        self.filters = IssueFilters {
            search_text: self.filters.search_text.clone(),
            ..IssueFilters::default()
        };
        self.tell_change(cx);
    }

    /// Whether a filter is on that stands under More.
    fn has_more_active(&self) -> bool {
        self.filters.active().iter().any(|filter| {
            !matches!(
                filter.kind,
                FilterKind::Values(
                    FilterField::Project | FilterField::Priority | FilterField::Level | FilterField::Environment
                ) | FilterKind::AssignedTo
                    | FilterKind::LastSeen
            )
        })
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .flex_shrink_0()
            .gap(SPACE_S)
            .px(SPACE_L)
            .py(SPACE_M)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child("Filters"))
            .child(
                Button::new("clear-panel-filters")
                    .ghost()
                    .small()
                    .label("Clear all")
                    .accessibility_label("Clear all filters in the panel")
                    .disabled(self.filters.active().is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.clear(cx))),
            )
            .child(
                Button::new("close-filters")
                    .small()
                    .label("Done")
                    .accessibility_label("Close the filters")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(FilterPanelEvent::Closed))),
            )
    }

    fn render_common(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        if !self.offered_projects.is_empty() {
            let projects = self
                .offered_projects
                .iter()
                .map(|project| (project.clone(), project.clone()))
                .collect();
            rows.push(self.render_value_row(FilterField::Project, projects, cx));
        }
        if self.view == IssueView::Everyone {
            rows.push(self.render_assignee_row(cx));
        }
        rows.push(self.render_fixed_row(FilterField::Priority, cx));
        rows.push(self.render_fixed_row(FilterField::Level, cx));
        rows.push(
            self.render_row(
                &FilterKind::LastSeen,
                "Last seen",
                Select::new(&self.last_seen_choice)
                    .id("filter-last-seen")
                    .accessibility_label("Filter by last seen")
                    .small(),
                cx,
            ),
        );
        rows.push(self.render_text_row(FilterField::Environment, cx));
        rows
    }

    fn render_more(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        if FilterField::Badge.is_offered_in(self.view) {
            rows.push(self.render_fixed_row(FilterField::Badge, cx));
        }
        rows.push(
            self.render_row(
                &FilterKind::FirstSeen,
                "First seen",
                Select::new(&self.first_seen_choice)
                    .id("filter-first-seen")
                    .accessibility_label("Filter by first seen")
                    .small(),
                cx,
            ),
        );
        rows.push(
            self.render_row(
                &FilterKind::EventsAtLeast,
                "Events, at least",
                Input::new(&self.events_text)
                    .id("filter-events")
                    .aria_label("Events, at least")
                    .small(),
                cx,
            ),
        );
        if !self.view.is_from_sentry() {
            rows.push(
                self.render_row(
                    &FilterKind::UsersAtLeast,
                    "Users, at least",
                    Input::new(&self.users_text)
                        .id("filter-users")
                        .aria_label("Users, at least")
                        .small(),
                    cx,
                ),
            );
        }
        for field in [FilterField::Release, FilterField::FirstRelease, FilterField::ErrorType] {
            rows.push(self.render_text_row(field, cx));
        }
        rows.push(
            self.render_row(
                &FilterKind::Handled,
                "Handled",
                Select::new(&self.handled_choice)
                    .id("filter-handled")
                    .accessibility_label("Filter by handled or unhandled")
                    .small(),
                cx,
            ),
        );
        rows.push(self.render_text_row(FilterField::Browser, cx));
        rows.push(self.render_text_row(FilterField::System, cx));
        rows.push(self.render_fixed_row(FilterField::Category, cx));
        rows.push(self.render_text_row(FilterField::Url, cx));
        rows.push(self.render_text_row(FilterField::HttpStatus, cx));
        rows.push(self.render_tag_row(cx));
        rows
    }

    /// A filter under its name, with what is wrong with it.
    fn render_row(&self, kind: &FilterKind, label: &'static str, control: impl IntoElement, cx: &App) -> AnyElement {
        let problem = self
            .problem
            .as_ref()
            .filter(|(problem_kind, _)| problem_kind == kind)
            .map(|(_, problem)| {
                div()
                    .id("filter-problem")
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(*problem)
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(*problem)
            });
        v_flex()
            .w_full()
            .flex_shrink_0()
            .gap(px(6.))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(label))
            .child(control)
            .children(problem)
            .into_any_element()
    }

    fn render_fixed_row(&self, field: FilterField, cx: &mut Context<Self>) -> AnyElement {
        let choices = field
            .fixed_values()
            .iter()
            .map(|(value, label)| (value.to_string(), label.to_string()))
            .collect();
        self.render_value_row(field, choices, cx)
    }

    fn render_value_row(
        &self,
        field: FilterField,
        choices: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pills = self.render_value_pills(field, choices, cx);
        self.render_row(&FilterKind::Values(field), field.label(), pills, cx)
    }

    fn render_value_pills(&self, field: FilterField, choices: Vec<(String, String)>, cx: &mut Context<Self>) -> Div {
        let chosen_values = self.filters.values_of(field);
        let pills: Vec<Button> = choices
            .into_iter()
            .map(|(value, label)| {
                let pill_id = format!("pick-{}-{value}", field.id());
                let is_chosen = chosen_values.contains(&value);
                pill(pill_id, field.label(), &label, is_chosen, cx).on_click(cx.listener(move |this, _, _, cx| {
                    this.filters.toggle_value(field, &value);
                    this.tell_change(cx);
                }))
            })
            .collect();
        pill_line().children(pills)
    }

    /// A filter for texts of any kind: a field to type one, the chosen ones, and known ones that fit the typed text.
    fn render_text_row(&self, field: FilterField, cx: &mut Context<Self>) -> AnyElement {
        let Some((_, value_text)) = self.value_texts.iter().find(|(text_field, _)| *text_field == field) else {
            return div().into_any_element();
        };
        let chosen_values = self.filters.values_of(field).to_vec();
        let known_values = self
            .known_values
            .matching(field, &value_text.read(cx).value(), &chosen_values);
        let left_out_count = known_values.len().saturating_sub(OFFERED_VALUES);
        let choices: Vec<(String, String)> = chosen_values
            .into_iter()
            .chain(known_values.into_iter().take(OFFERED_VALUES))
            .map(|value| (value.clone(), value))
            .collect();
        let input = Input::new(value_text)
            .id(SharedString::from(format!("filter-{}", field.id())))
            .aria_label(format!("Add to the filter {}", field.label()))
            .small();
        let has_choices = !choices.is_empty();
        let pills = self.render_value_pills(field, choices, cx);
        let control = v_flex()
            .gap(px(6.))
            .child(input)
            .when(has_choices, |control| control.child(pills))
            .children(render_left_out(left_out_count, cx));
        self.render_row(&FilterKind::Values(field), field.label(), control, cx)
    }

    fn render_assignee_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let known_assignees = self
            .known_values
            .matching_assignees(&self.assignee_text.read(cx).value(), &self.filters.assigned_to);
        let left_out_count = known_assignees.len().saturating_sub(OFFERED_VALUES);
        let chosen_assignees = self
            .filters
            .assigned_to
            .iter()
            .cloned()
            .map(|assignee| (assignee, true));
        let offered_assignees = known_assignees
            .into_iter()
            .take(OFFERED_VALUES)
            .map(|assignee| (assignee, false));
        let pills: Vec<Button> = chosen_assignees
            .chain(offered_assignees)
            .map(|(assignee, is_chosen)| {
                let label = assignee.label();
                // Two people can share a name, but not an address.
                let pill_id = match &assignee {
                    AssigneeFilter::Person { email, .. } => format!("pick-assignee-{email}"),
                    _ => format!("pick-assignee-{label}"),
                };
                pill(pill_id, "Assigned to", &label, is_chosen, cx).on_click(cx.listener(move |this, _, _, cx| {
                    this.filters.toggle_assignee(assignee.clone());
                    this.tell_change(cx);
                }))
            })
            .collect();
        let control = v_flex()
            .gap(px(6.))
            .child(
                Input::new(&self.assignee_text)
                    .id("filter-assignee")
                    .aria_label("Add to the filter Assigned to")
                    .small(),
            )
            .child(pill_line().children(pills))
            .children(render_left_out(left_out_count, cx));
        self.render_row(&FilterKind::AssignedTo, "Assigned to", control, cx)
    }

    fn render_tag_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut pills = Vec::new();
        for (name, values) in &self.filters.tags {
            for value in values {
                let label = format!("{name}: {value}");
                let clicked_name = name.clone();
                let clicked_value = value.clone();
                pills.push(
                    pill(format!("pick-tag-{label}"), "Tag", &label, true, cx).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.filters.toggle_tag(&clicked_name, &clicked_value);
                            this.tell_change(cx);
                        },
                    )),
                );
            }
        }
        let control = v_flex()
            .gap(px(6.))
            .child(
                h_flex()
                    .gap(px(6.))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.tag_name)
                                .id("filter-tag-name")
                                .aria_label("Tag name")
                                .small(),
                        ),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.tag_value)
                                .id("filter-tag-value")
                                .aria_label("Tag value")
                                .small(),
                        ),
                    )
                    .child(
                        Button::new("add-tag-filter")
                            .small()
                            .label("Add")
                            .accessibility_label("Add the tag to the filters")
                            .on_click(cx.listener(|this, _, window, cx| this.add_typed_tag(window, cx))),
                    ),
            )
            .when(!pills.is_empty(), |control| control.child(pill_line().children(pills)));
        self.render_row(&FilterKind::Tag(String::new()), "Any other tag", control, cx)
    }
}

impl Render for FilterPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (more_label, more_icon) = if self.is_more_shown {
            ("Fewer filters", IconName::ChevronUp)
        } else {
            ("More filters", IconName::ChevronDown)
        };
        let mut rows = self.render_common(cx);
        rows.push(
            h_flex()
                .flex_shrink_0()
                .child(
                    Button::new("more-filters")
                        .ghost()
                        .small()
                        .ml(px(-8.))
                        .label(more_label)
                        .icon(Icon::new(more_icon))
                        .aria_expanded(self.is_more_shown)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.is_more_shown = !this.is_more_shown;
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );
        if self.is_more_shown {
            rows.extend(self.render_more(cx));
        }
        v_flex()
            .id("filter-panel")
            .test_support()
            .role(Role::Group)
            .aria_label("Filter panel")
            .track_focus(&self.focus_handle)
            .absolute()
            .top_0()
            .bottom_0()
            .left(SIDEBAR_WIDTH)
            .w(px(400.))
            .occlude()
            .bg(cx.theme().popover)
            .border_r_1()
            .border_color(cx.theme().border)
            .shadow_lg()
            .child(self.render_header(cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_flex()
                            .id("filter-rows")
                            .test_support()
                            .size_full()
                            .p(SPACE_L)
                            .gap(SPACE_L)
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll_handle)
                            .children(rows),
                    )
                    .vertical_scrollbar(&self.scroll_handle),
            )
    }
}

/// How many known values a filter offers before the user types.
const OFFERED_VALUES: usize = 10;

const UNSEARCHABLE: &str = "Sentry cannot search for a value that ends with a backslash or has one before a star.";

fn seen_choices() -> Vec<FilterChoice<Option<SeenFilter>>> {
    let any_time = FilterChoice {
        name: "Any time".into(),
        value: None,
    };
    let seen_filters = SeenFilter::all().into_iter().map(|seen_filter| FilterChoice {
        name: seen_filter.label().into(),
        value: Some(seen_filter),
    });
    std::iter::once(any_time).chain(seen_filters).collect()
}

fn handled_choices() -> Vec<FilterChoice<Option<bool>>> {
    let choice = |name: &'static str, value: Option<bool>| FilterChoice {
        name: name.into(),
        value,
    };
    vec![
        choice("Handled or unhandled", None),
        choice(handled_label(false), Some(false)),
        choice(handled_label(true), Some(true)),
    ]
}

fn choose<T: Clone + PartialEq + 'static>(
    choice: &Entity<SelectState<Vec<FilterChoice<T>>>>,
    value: T,
    window: &mut Window,
    cx: &mut App,
) {
    if choice.read(cx).selected_value() != Some(&value) {
        choice.update(cx, |choice, cx| choice.set_selected_value(&value, window, cx));
    }
}

/// An empty text is no number, and so is zero, which every issue has.
fn typed_number(text: &str) -> Result<Option<u64>, std::num::ParseIntError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let number: u64 = text.parse()?;
    Ok(Some(number).filter(|number| *number > 0))
}

fn pill_line() -> Div {
    h_flex().flex_wrap().gap(px(6.))
}

/// A value to choose. A chosen one has a check mark too, so it can be told without its colour.
fn pill(pill_id: String, group: &str, label: &str, is_chosen: bool, cx: &App) -> Button {
    let chosen_opacity = if cx.theme().is_dark() { 0.18 } else { 0.26 };
    Button::new(SharedString::from(pill_id))
        .small()
        .label(clean_line(label, 44))
        .accessibility_label(format!("{group}: {label}"))
        .aria_selected(is_chosen)
        // Without it the pointer, which is still on a value just chosen, would paint it like the others.
        .selected(is_chosen)
        .when(is_chosen, |button| {
            button
                .text_color(cx.theme().foreground)
                .icon(Icon::new(IconName::Check))
                .bg(cx.theme().primary.opacity(chosen_opacity))
                .border_color(cx.theme().primary)
        })
}

fn render_left_out(left_out_count: usize, cx: &App) -> Option<Div> {
    (left_out_count > 0).then(|| {
        div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(format!("{left_out_count} more, type to find them"))
    })
}
