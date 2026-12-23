use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Div, Entity, FocusHandle, FontWeight, Role, SharedString, Subscription,
    TestSupportExt as _, Window, div, px, relative, size,
};

use crate::actions::build_prompt::PlaceholderGroup;
use crate::actions::template_form::{VariableRow, placeholder_warning, preview_template, variable_rows};
use crate::config::templates::{PromptTemplate, Templates};
use crate::support::errors::AppError;
use crate::ui::UiContext;
use crate::ui::theme::{SPACE_M, SPACE_S, SPACE_XL};
use crate::ui::windows::badge::badge;
use crate::ui::windows::sidebar::{SelectNext, SelectPrevious, SidebarList, list_row, sidebar};
use crate::ui::windows::status::{Status, Tone};
use crate::ui::windows::text_editor::text_editor_with;
use crate::ui::windows::{CloseWindow, WINDOW_CONTEXT, WindowKind, show};

/// The templates on the left and, for the shown one, its text with the variables and a preview. Save, Reset and
/// Delete act on `shown_template`, never on a row number.
pub struct TemplatesWindow {
    focus_handle: FocusHandle,
    template_list: SidebarList,
    templates: Templates,
    shown_template: Option<PromptTemplate>,
    name: Entity<InputState>,
    body: Entity<TextareaState>,
    is_safety_check_included: bool,
    preview: Entity<TextareaState>,
    variables: Vec<VariableRow>,
    can_edit: bool,
    status: Option<Status>,
    _subscriptions: Vec<Subscription>,
}

pub fn open(cx: &mut App) {
    show(
        WindowKind::Templates,
        size(px(1080.), px(760.)),
        size(px(920.), px(620.)),
        cx,
        |window, cx| cx.new(|cx| TemplatesWindow::new(window, cx)),
    );
}

impl TemplatesWindow {
    /// Reads `templates.json` again, so edits made elsewhere show up. An invalid file is reported and nothing can be
    /// changed, so it is never overwritten.
    fn new(window: &mut Window, cx: &mut Context<Self>) -> TemplatesWindow {
        let (can_edit, status) = match Templates::load(&cx.global::<UiContext>().paths.config_dir) {
            Ok(templates) => {
                cx.global_mut::<UiContext>().watcher.update_templates(templates);
                (true, None)
            }
            Err(error) => (false, Some(Status::new(Tone::Error, error.to_string()))),
        };
        let templates = cx.global::<UiContext>().watcher.templates().clone();
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name in the Action list"));
        let body = cx.new(|cx| TextareaState::new(window, cx));
        let preview = cx.new(|cx| TextareaState::new(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&name, window, Self::save_on_return),
            cx.subscribe_in(&body, window, Self::follow_body),
        ];
        let first_template = templates.templates.first().cloned();
        let mut templates_window = TemplatesWindow {
            focus_handle: cx.focus_handle(),
            template_list: SidebarList::new(cx),
            templates,
            shown_template: None,
            name,
            body,
            is_safety_check_included: true,
            preview,
            variables: variable_rows(),
            can_edit,
            status,
            _subscriptions: subscriptions,
        };
        templates_window.show_template(first_template, window, cx);
        templates_window.template_list.focus(window, cx);
        templates_window
    }

    /// Fills the form from the saved template. Unsaved edits to the one shown before are dropped.
    fn show_template(&mut self, template: Option<PromptTemplate>, window: &mut Window, cx: &mut Context<Self>) {
        let form = template.clone().unwrap_or_default();
        self.shown_template = template;
        self.is_safety_check_included = form.include_safety_check;
        self.name.update(cx, |name, cx| name.set_value(form.name, window, cx));
        self.body.update(cx, |body, cx| body.set_value(form.body, window, cx));
        self.refresh_preview(window, cx);
    }

    fn refresh_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let preview_text = preview_template(&self.body.read(cx).value(), self.is_safety_check_included);
        self.preview
            .update(cx, |preview, cx| preview.set_value(preview_text, window, cx));
        cx.notify();
    }

    fn follow_body(
        &mut self,
        _: &Entity<TextareaState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, InputEvent::Change) {
            self.refresh_preview(window, cx);
        }
    }

    fn save_on_return(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, InputEvent::PressEnter { .. }) {
            self.save(window, cx);
        }
    }

    fn select_template(&mut self, template_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_shown(template_id) {
            return;
        }
        let Some(position) = self.position_of(template_id) else {
            return;
        };
        if self.can_edit {
            self.status = None;
        }
        self.template_list.scroll_to_row(position);
        self.show_template(self.templates.templates.get(position).cloned(), window, cx);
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
        if let Some(template) = self.templates.templates.get(position).cloned() {
            self.select_template(&template.id, window, cx);
        }
    }

    fn add_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_added = self.change_templates("Template added: write its text, then Save.", window, cx, |templates| {
            Ok(templates.add("New template"))
        });
        if is_added {
            self.name.update(cx, |name, cx| name.focus(window, cx));
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(template_id) = self.editable_template_id() else {
            return;
        };
        let name = self.name.read(cx).value();
        let body = self.body.read(cx).value();
        let include_safety_check = self.is_safety_check_included;
        self.change_templates("Template saved.", window, cx, |templates| {
            templates.update(&template_id, &name, &body, include_safety_check)?;
            Ok(template_id)
        });
    }

    fn reset_to_default(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(template_id) = self.editable_template_id() else {
            return;
        };
        self.change_templates("Template reset to its default text.", window, cx, |templates| {
            templates.reset(&template_id)?;
            Ok(template_id)
        });
    }

    fn delete_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(template_id) = self.editable_template_id() else {
            return;
        };
        self.change_templates("Template deleted.", window, cx, |templates| {
            templates.delete(&template_id)?;
            Ok(String::new())
        });
    }

    /// Loads `templates.json`, applies `change`, saves it and hands the result to the Watcher, which an open Issue
    /// window follows. `change` returns the id of the template to show afterwards. On any error nothing is saved, the
    /// form keeps what the user typed, and the answer is `false`.
    fn change_templates(
        &mut self,
        done_text: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Templates) -> Result<String, AppError>,
    ) -> bool {
        let config_dir = cx.global::<UiContext>().paths.config_dir.clone();
        let changed = Templates::load(&config_dir).and_then(|mut templates| {
            let next_template_id = change(&mut templates)?;
            templates.save(&config_dir)?;
            Ok((templates, next_template_id))
        });
        let (templates, next_template_id) = match changed {
            Ok(changed) => changed,
            Err(error) => {
                self.status = Some(Status::new(Tone::Error, error.to_string()));
                cx.notify();
                return false;
            }
        };
        self.templates = templates.clone();
        cx.global_mut::<UiContext>().watcher.update_templates(templates);
        let position = self.position_of(&next_template_id).unwrap_or(0);
        self.template_list.scroll_to_row(position);
        self.show_template(self.templates.templates.get(position).cloned(), window, cx);
        self.status = Some(Status::new(Tone::Success, done_text));
        true
    }

    /// Puts one placeholder on the clipboard, ready to paste into the prompt text.
    fn copy_variable(&mut self, placeholder: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(placeholder.to_string()));
        self.status = Some(Status::new(Tone::Success, format!("Copied {placeholder}")));
        cx.notify();
    }

    fn editable_template_id(&self) -> Option<String> {
        self.shown_template
            .as_ref()
            .filter(|_| self.can_edit)
            .map(|template| template.id.clone())
    }

    fn position_of(&self, template_id: &str) -> Option<usize> {
        self.templates
            .templates
            .iter()
            .position(|template| template.id == template_id)
    }

    fn shown_position(&self) -> Option<usize> {
        self.shown_template
            .as_ref()
            .and_then(|template| self.position_of(&template.id))
    }

    fn is_shown(&self, template_id: &str) -> bool {
        self.shown_template
            .as_ref()
            .is_some_and(|template| template.id == template_id)
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = Vec::new();
        for template in &self.templates.templates {
            rows.push(self.render_row(template, cx));
        }
        sidebar(cx)
            .child(self.template_list.render("template-list", "Templates", rows, cx))
            .child(
                div().p(SPACE_M).border_t_1().border_color(cx.theme().border).child(
                    Button::new("new-template")
                        .label("New template")
                        .icon(Icon::new(IconName::Plus))
                        .w_full()
                        .disabled(!self.can_edit)
                        .on_click(cx.listener(|this, _, window, cx| this.add_template(window, cx))),
                ),
            )
    }

    fn render_row(&self, template: &PromptTemplate, cx: &mut Context<Self>) -> AnyElement {
        let kind_badge = if template.builtin {
            badge("Built in", cx.theme().muted_foreground)
        } else {
            badge("Custom", cx.theme().warning)
        };
        let content = h_flex()
            .w_full()
            .justify_between()
            .gap(SPACE_S)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(template.name.clone()),
            )
            .child(kind_badge);
        let clicked_id = template.id.clone();
        list_row(
            SharedString::from(format!("template-{}", template.id)),
            template.name.clone(),
            self.is_shown(&template.id),
            content,
            cx,
            cx.listener(move |this, _, window, cx| this.select_template(&clicked_id, window, cx)),
        )
    }

    fn render_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let warning = placeholder_warning(&self.body.read(cx).value());
        let can_edit = self.can_edit;
        v_flex()
            .flex_1()
            .min_h_0()
            .p(SPACE_XL)
            .gap(SPACE_M)
            .child(
                h_flex().flex_shrink_0().gap(SPACE_M).child(heading("Name")).child(
                    div().flex_1().min_w_0().child(
                        Input::new(&self.name)
                            .id("template-name")
                            .aria_label("Name")
                            .disabled(!can_edit),
                    ),
                ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .gap(SPACE_S)
                    .child(heading("Prompt text"))
                    .child(text_editor_with(&self.body, "Prompt text", cx, |textarea| {
                        textarea.disabled(!can_edit)
                    }))
                    .when(!warning.is_empty(), |column| {
                        column.child(Status::new(Tone::Warning, warning).render("placeholder-warning", cx))
                    }),
            )
            .child(self.render_safety_switch(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .gap(SPACE_XL)
                    .child(self.render_variables(cx))
                    .child(
                        v_flex()
                            .w(relative(0.5))
                            .min_w_0()
                            .h_full()
                            .gap(SPACE_S)
                            .child(heading_with_hint("Preview", "with a sample issue", cx))
                            .child(text_editor_with(&self.preview, "Preview", cx, |textarea| {
                                textarea.readonly(true)
                            })),
                    ),
            )
    }

    fn render_safety_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .flex_shrink_0()
            .gap(SPACE_S)
            .child(
                Switch::new("safety-check")
                    .accessibility_label("Include safety check")
                    .checked(self.is_safety_check_included)
                    .disabled(!self.can_edit)
                    .on_change(cx.listener(|this, is_checked: &bool, window, cx| {
                        this.is_safety_check_included = *is_checked;
                        this.refresh_preview(window, cx);
                    })),
            )
            .child(div().text_sm().child("Include safety check"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("It goes where the text says {safety}, or first."),
            )
    }

    fn render_variables(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = Vec::new();
        let mut shown_group: Option<PlaceholderGroup> = None;
        for (row_position, variable) in self.variables.iter().enumerate() {
            if shown_group != Some(variable.group) {
                shown_group = Some(variable.group);
                rows.push(render_variable_group(variable.group, cx));
            }
            rows.push(self.render_variable(row_position, variable, cx));
        }
        v_flex()
            .w(relative(0.5))
            .min_w_0()
            .h_full()
            .gap(SPACE_S)
            .child(heading_with_hint("Variables", "click one to copy it", cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .overflow_hidden()
                    .child(v_flex().size_full().p(px(4.)).children(rows).overflow_y_scrollbar()),
            )
    }

    fn render_variable(&self, row_position: usize, variable: &VariableRow, cx: &mut Context<Self>) -> AnyElement {
        let hover_color = cx.theme().foreground.opacity(0.06);
        let muted_color = cx.theme().muted_foreground;
        let placeholder = variable.placeholder.clone();
        v_flex()
            .id(("variable", row_position))
            .test_support()
            .role(Role::Button)
            .aria_label(variable.placeholder.clone())
            .aria_description(variable.meaning.clone())
            .w_full()
            .flex_shrink_0()
            .px(SPACE_S)
            .py(px(5.))
            .gap(px(1.))
            .rounded(cx.theme().radius)
            .cursor_pointer()
            .hover(move |style| style.bg(hover_color))
            .on_click(cx.listener(move |this, _, _, cx| this.copy_variable(&placeholder, cx)))
            .child(
                h_flex()
                    .gap(SPACE_S)
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(cx.theme().mono_font_size)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(variable.placeholder.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .child(variable.meaning.clone()),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_xs()
                    .text_color(muted_color)
                    .child(variable.sample_value.clone()),
            )
            .into_any_element()
    }

    /// Built-in templates can be reset and the user's own can be deleted, so only the one that applies is shown.
    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_builtin = self.shown_template.as_ref().is_some_and(|template| template.builtin);
        let is_disabled = !self.can_edit || self.shown_template.is_none();
        let left_button = if is_builtin {
            Button::new("reset-to-default")
                .label("Reset to default")
                .on_click(cx.listener(|this, _, window, cx| this.reset_to_default(window, cx)))
        } else {
            Button::new("delete-template")
                .danger()
                .outline()
                .label("Delete")
                .on_click(cx.listener(|this, _, window, cx| this.delete_template(window, cx)))
        };
        h_flex()
            .flex_shrink_0()
            .gap(SPACE_S)
            .px(SPACE_XL)
            .py(SPACE_M)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(left_button.disabled(is_disabled))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(SPACE_S)
                    .children(self.status.as_ref().map(|status| status.render("template-status", cx))),
            )
            .child(
                Button::new("close")
                    .label("Close")
                    .min_w(px(84.))
                    .on_click(|_, window, _| window.remove_window()),
            )
            .child(
                Button::new("save")
                    .primary()
                    .label("Save")
                    .min_w(px(84.))
                    .disabled(is_disabled)
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            )
    }
}

impl Render for TemplatesWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .child(self.render_form(cx))
                    .child(self.render_footer(cx)),
            )
    }
}

/// The line above a group's variables.
fn render_variable_group(group: PlaceholderGroup, cx: &App) -> AnyElement {
    let hint = match group {
        PlaceholderGroup::Issue => "",
        PlaceholderGroup::LatestEvent => "loaded from Sentry when a template uses it",
    };
    h_flex()
        .flex_shrink_0()
        .gap(SPACE_S)
        .px(SPACE_S)
        .pt(SPACE_S)
        .pb(px(3.))
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(div().font_weight(FontWeight::SEMIBOLD).child(group.label()))
        .child(div().min_w_0().truncate().child(hint))
        .into_any_element()
}

fn heading(title: &'static str) -> Div {
    div()
        .flex_shrink_0()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
}

fn heading_with_hint(title: &'static str, hint: &'static str, cx: &App) -> Div {
    h_flex()
        .flex_shrink_0()
        .gap(SPACE_S)
        .child(heading(title))
        .child(div().text_sm().text_color(cx.theme().muted_foreground).child(hint))
}
