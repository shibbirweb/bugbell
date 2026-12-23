use std::ops::RangeInclusive;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, NumberInput, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IndexPath, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, FocusHandle, FontWeight, Subscription, Window, div, px, relative, size};

use crate::actions::check_connection::{check_connection, connection_message};
use crate::actions::settings_form::{
    SettingsForm, form_from_settings, mapping_problem, missing_repo_folders, number_from_text, open_claude_in_at,
    open_claude_in_index, open_claude_in_labels, settings_from_form, token_to_save,
};
use crate::actions::sync_login_item::sync_login_item;
use crate::jobs::check_assignments::PollCommand;
use crate::support::errors::AppError;
use crate::ui::UiContext;
use crate::ui::theme::{SPACE_L, SPACE_M, SPACE_S, SPACE_XL};
use crate::ui::windows::status::{Status, Tone};
use crate::ui::windows::text_editor::text_editor;
use crate::ui::windows::{CloseWindow, WINDOW_CONTEXT, WindowKind, show, templates};

const POLL_MINUTES: RangeInclusive<i32> = 1..=1440;
const SNOOZE_MINUTES: RangeInclusive<i32> = 1..=10080;
const ISSUES_PER_LOAD: RangeInclusive<i32> = 5..=100;

/// The Settings form. It lives as long as its window, so a typed token is gone when the window closes.
pub struct SettingsWindow {
    focus_handle: FocusHandle,
    sentry_base_url: Entity<InputState>,
    org_slug: Entity<InputState>,
    token: Entity<InputState>,
    poll_minutes: Entity<InputState>,
    snooze_minutes: Entity<InputState>,
    issues_per_load: Entity<InputState>,
    notifies_changes: bool,
    has_quiet_hours: bool,
    quiet_from: Entity<InputState>,
    quiet_to: Entity<InputState>,
    open_claude_in: Entity<SelectState<Vec<&'static str>>>,
    claude_command: Entity<InputState>,
    mapping_text: Entity<TextareaState>,
    is_start_at_login: bool,
    has_token: bool,
    is_testing: bool,
    mapping_problem: Option<String>,
    connection_status: Option<Status>,
    save_status: Option<Status>,
    _subscriptions: Vec<Subscription>,
}

pub fn open(cx: &mut App) {
    show(
        WindowKind::Settings,
        size(px(940.), px(770.)),
        size(px(860.), px(560.)),
        cx,
        |window, cx| cx.new(|cx| SettingsWindow::new(window, cx)),
    );
}

impl SettingsWindow {
    /// Fills the form from the saved settings. The token field stays empty; its placeholder says when the keychain
    /// holds a token, and the keychain is only written when the user types a new one.
    fn new(window: &mut Window, cx: &mut Context<Self>) -> SettingsWindow {
        let form = form_from_settings(cx.global::<UiContext>().watcher.settings());
        let has_token = cx.global::<UiContext>().has_token();
        let sentry_base_url = text_field(form.sentry_base_url, "https://sentry.io", window, cx);
        let org_slug = text_field(form.org_slug, "acme", window, cx);
        let token = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(token_placeholder(has_token))
        });
        let poll_minutes = number_field(form.poll_minutes, POLL_MINUTES, window, cx);
        let snooze_minutes = number_field(form.snooze_minutes, SNOOZE_MINUTES, window, cx);
        let issues_per_load = number_field(form.issues_per_load, ISSUES_PER_LOAD, window, cx);
        let quiet_from = text_field(form.quiet_from, "20:00", window, cx);
        let quiet_to = text_field(form.quiet_to, "09:00", window, cx);
        let claude_command = text_field(form.claude_command, "claude", window, cx);
        let open_claude_in = cx.new(|cx| {
            let choice_row = usize::try_from(open_claude_in_index(form.open_claude_in)).unwrap_or(0);
            SelectState::new(open_claude_in_labels(), Some(IndexPath::new(choice_row)), window, cx)
        });
        let mapping_problem = mapping_problem(&form.mapping_text);
        let mapping_text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .soft_wrap(false)
                .placeholder("web-backend = /path/to/repo")
                .default_value(form.mapping_text)
        });

        let one_line_fields = [
            &sentry_base_url,
            &org_slug,
            &token,
            &poll_minutes,
            &snooze_minutes,
            &issues_per_load,
            &quiet_from,
            &quiet_to,
            &claude_command,
        ];
        let mut subscriptions: Vec<Subscription> = one_line_fields
            .into_iter()
            .map(|field| cx.subscribe_in(field, window, Self::save_on_return))
            .collect();
        subscriptions.push(cx.subscribe(&mapping_text, Self::check_mapping));

        sentry_base_url.update(cx, |field, cx| field.focus(window, cx));
        SettingsWindow {
            focus_handle: cx.focus_handle(),
            sentry_base_url,
            org_slug,
            token,
            poll_minutes,
            snooze_minutes,
            issues_per_load,
            notifies_changes: form.notify_changes,
            has_quiet_hours: form.has_quiet_hours,
            quiet_from,
            quiet_to,
            open_claude_in,
            claude_command,
            mapping_text,
            is_start_at_login: form.start_at_login,
            has_token,
            is_testing: false,
            mapping_problem,
            connection_status: None,
            save_status: None,
            _subscriptions: subscriptions,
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

    fn check_mapping(&mut self, mapping_text: Entity<TextareaState>, event: &InputEvent, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::Change) {
            self.mapping_problem = mapping_problem(&mapping_text.read(cx).value());
            cx.notify();
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_status = self.save_form(window, cx);
        if self.save_status.is_none() {
            window.remove_window();
        }
        cx.notify();
    }

    /// Saves everything and returns what the user must still read; nothing means the window can close.
    fn save_form(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Status> {
        let mut settings = match self.read_form(cx).and_then(|form| settings_from_form(&form)) {
            Ok(settings) => settings,
            Err(error) => return Some(Status::new(Tone::Error, error.to_string())),
        };
        settings.issue_views = cx.global::<UiContext>().watcher.settings().issue_views.clone();
        if let Err(error) = settings.save(&cx.global::<UiContext>().paths.config_dir) {
            return Some(Status::new(Tone::Error, error.to_string()));
        }
        let typed_token = self.token.read(cx).value();
        if let Some(token) = token_to_save(&typed_token)
            && let Err(error) = cx.global::<UiContext>().services.secret_store.set_token(token)
        {
            let message = format!("Settings saved, but the token was not: {error}");
            return Some(Status::new(Tone::Warning, message));
        }
        self.clear_token_field(window, cx);

        let context = cx.global_mut::<UiContext>();
        context.watcher.update_settings(settings.clone());
        context.send_poll_command(PollCommand::SettingsChanged(Box::new(settings.clone())));
        if let Err(error) = sync_login_item(context.login_item.as_ref(), settings.start_at_login) {
            return Some(Status::new(Tone::Warning, format!("Settings saved, but {error}")));
        }
        let missing_folders: Vec<String> = missing_repo_folders(&settings)
            .iter()
            .map(|repo_path| repo_path.display().to_string())
            .collect();
        if missing_folders.is_empty() {
            return None;
        }
        let message = format!("Saved. These repo folders do not exist: {}", missing_folders.join(", "));
        Some(Status::new(Tone::Warning, message))
    }

    /// Fetches once on a background thread with the values in the form, so a slow Sentry never freezes the window.
    fn test_connection(&mut self, cx: &mut Context<Self>) {
        let settings = match self.read_form(cx).and_then(|form| settings_from_form(&form)) {
            Ok(settings) => settings,
            Err(error) => {
                self.connection_status = Some(Status::new(Tone::Error, error.to_string()));
                cx.notify();
                return;
            }
        };
        let typed_token = self.token.read(cx).value();
        let services = cx.global::<UiContext>().services.clone();
        self.is_testing = true;
        self.connection_status = Some(Status::new(Tone::Neutral, "Testing the connection..."));
        cx.notify();
        let checking = cx.background_spawn(async move {
            check_connection(
                services.issue_source.as_ref(),
                services.secret_store.as_ref(),
                &settings,
                token_to_save(&typed_token),
            )
        });
        cx.spawn(async move |settings_window, cx| {
            let result = checking.await;
            // The window may be closed by now; then there is nobody to tell.
            let _ = settings_window.update(cx, |settings_window, cx| {
                let tone = if result.is_ok() { Tone::Success } else { Tone::Error };
                settings_window.is_testing = false;
                settings_window.connection_status = Some(Status::new(tone, connection_message(&result)));
                cx.notify();
            });
        })
        .detach();
    }

    fn remove_token(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let context = cx.global::<UiContext>();
        let status = match context.services.secret_store.delete_token() {
            Ok(()) => {
                context.send_poll_command(PollCommand::SettingsChanged(Box::new(
                    context.watcher.settings().clone(),
                )));
                Status::new(Tone::Neutral, "Token removed from the keychain.")
            }
            Err(error) => Status::new(Tone::Error, error.to_string()),
        };
        self.connection_status = Some(status);
        self.clear_token_field(window, cx);
        cx.notify();
    }

    fn clear_token_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.has_token = cx.global::<UiContext>().has_token();
        let placeholder = token_placeholder(self.has_token);
        self.token.update(cx, |token, cx| {
            token.set_value("", window, cx);
            token.set_placeholder(placeholder, window, cx);
        });
    }

    fn read_form(&self, cx: &App) -> Result<SettingsForm, AppError> {
        let choice_index = self
            .open_claude_in
            .read(cx)
            .selected_value()
            .and_then(|label| open_claude_in_labels().iter().position(|choice| choice == label))
            .and_then(|position| i32::try_from(position).ok())
            .unwrap_or(0);
        Ok(SettingsForm {
            sentry_base_url: self.sentry_base_url.read(cx).value().to_string(),
            org_slug: self.org_slug.read(cx).value().to_string(),
            poll_minutes: number_from_text("Check every", &self.poll_minutes.read(cx).value(), POLL_MINUTES)?,
            snooze_minutes: number_from_text(
                "Later snoozes for",
                &self.snooze_minutes.read(cx).value(),
                SNOOZE_MINUTES,
            )?,
            notify_changes: self.notifies_changes,
            has_quiet_hours: self.has_quiet_hours,
            quiet_from: self.quiet_from.read(cx).value().to_string(),
            quiet_to: self.quiet_to.read(cx).value().to_string(),
            claude_command: self.claude_command.read(cx).value().to_string(),
            open_claude_in: open_claude_in_at(choice_index),
            start_at_login: self.is_start_at_login,
            issues_per_load: number_from_text(
                "Issues per load",
                &self.issues_per_load.read(cx).value(),
                ISSUES_PER_LOAD,
            )?,
            mapping_text: self.mapping_text.read(cx).value().to_string(),
        })
    }

    fn render_sentry(&self, cx: &mut Context<Self>) -> impl IntoElement {
        section("Sentry", cx)
            .child(row(
                "Sentry URL",
                Input::new(&self.sentry_base_url)
                    .id("sentry-url")
                    .aria_label("Sentry URL"),
            ))
            .child(row(
                "Organization",
                Input::new(&self.org_slug)
                    .id("organization")
                    .aria_label("Organization slug"),
            ))
            .child(row(
                "Personal token",
                h_flex()
                    .gap(SPACE_S)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.token).id("token").aria_label("Personal token")),
                    )
                    .child(
                        Button::new("remove-token")
                            .label("Remove")
                            .disabled(!self.has_token)
                            .on_click(cx.listener(|this, _, window, cx| this.remove_token(window, cx))),
                    ),
            ))
            .child(row(
                "",
                v_flex()
                    .items_start()
                    .gap(SPACE_S)
                    .child(
                        Button::new("test-connection")
                            .label("Test connection")
                            .loading(self.is_testing)
                            .on_click(cx.listener(|this, _, _, cx| this.test_connection(cx))),
                    )
                    .children(
                        self.connection_status
                            .as_ref()
                            .map(|status| status.render("connection-status", cx)),
                    ),
            ))
    }

    fn render_checking(&self, cx: &mut Context<Self>) -> impl IntoElement {
        section("Checking", cx)
            .child(number_row("Check every", &self.poll_minutes, "minutes", cx))
            .child(number_row("Later snoozes for", &self.snooze_minutes, "minutes", cx))
            .child(number_row("Issues per load", &self.issues_per_load, "issues", cx))
            .child(row(
                "Notifications",
                h_flex()
                    .items_start()
                    .gap(SPACE_S)
                    .child(
                        Switch::new("notify-changes")
                            .mt(px(5.))
                            .accessibility_label("Also notify when an issue comes back or gets worse")
                            .checked(self.notifies_changes)
                            .on_change(cx.listener(|this, is_checked: &bool, _, cx| {
                                this.notifies_changes = *is_checked;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pt(px(5.))
                            .text_sm()
                            .child("Also notify when an issue comes back or gets worse"),
                    ),
            ))
            .child(self.render_quiet_hours(cx))
    }

    /// The times show only while the quiet hours are on.
    fn render_quiet_hours(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let time_field = |field: &Entity<InputState>, field_id: &'static str, label: &'static str| {
            div().w(px(64.)).child(Input::new(field).id(field_id).aria_label(label))
        };
        row(
            "Quiet hours",
            h_flex()
                .min_h(px(32.))
                .gap(SPACE_S)
                .child(
                    Switch::new("quiet-hours")
                        .accessibility_label("Quiet hours")
                        .checked(self.has_quiet_hours)
                        .on_change(cx.listener(|this, is_checked: &bool, _, cx| {
                            this.has_quiet_hours = *is_checked;
                            cx.notify();
                        })),
                )
                .when(self.has_quiet_hours, |times| {
                    times
                        .child(time_field(&self.quiet_from, "quiet-from", "Quiet hours from"))
                        .child(div().text_sm().text_color(cx.theme().muted_foreground).child("to"))
                        .child(time_field(&self.quiet_to, "quiet-to", "Quiet hours to"))
                }),
        )
    }

    fn render_general(&self, cx: &mut Context<Self>) -> impl IntoElement {
        section("General", cx).child(row(
            "Start at login",
            Switch::new("start-at-login")
                .mt(px(5.))
                .accessibility_label("Start at login")
                .checked(self.is_start_at_login)
                .on_change(cx.listener(|this, is_checked: &bool, _, cx| {
                    this.is_start_at_login = *is_checked;
                    cx.notify();
                })),
        ))
    }

    fn render_claude(&self, cx: &mut Context<Self>) -> impl IntoElement {
        section("Claude", cx)
            .child(row(
                "Open Claude in",
                Select::new(&self.open_claude_in)
                    .id("open-claude-in")
                    .accessibility_label("Open Claude in"),
            ))
            .child(row(
                "Claude command",
                Input::new(&self.claude_command)
                    .id("claude-command")
                    .aria_label("Claude command"),
            ))
            .child(row(
                "Prompts",
                h_flex().child(
                    Button::new("prompt-templates")
                        .label("Prompt templates...")
                        .on_click(|_, _, cx| templates::open(cx)),
                ),
            ))
    }

    fn render_projects(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let problem = self
            .mapping_problem
            .as_ref()
            .map(|problem| Status::new(Tone::Error, problem.clone()).render("mapping-problem", cx));
        section("Projects", cx)
            .flex_1()
            .min_h_0()
            .child(
                v_flex()
                    .gap_1()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("One Sentry project per line, then its repo folder. Example:")
                    .child(
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(cx.theme().mono_font_size)
                            .child("web-backend = /path/to/repo"),
                    ),
            )
            .child(text_editor(&self.mapping_text, "Projects", cx))
            .children(problem)
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .flex_shrink_0()
            .gap(SPACE_L)
            .px(SPACE_XL)
            .py(SPACE_M)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .children(self.save_status.as_ref().map(|status| status.render("save-status", cx))),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap(SPACE_S)
                    .child(
                        Button::new("cancel")
                            .label("Cancel")
                            .min_w(px(84.))
                            .on_click(|_, window, _| window.remove_window()),
                    )
                    .child(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .min_w(px(84.))
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
                    ),
            )
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .key_context(WINDOW_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .bg(cx.theme().sidebar)
            .text_color(cx.theme().foreground)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .child(
                        div().w(relative(0.5)).h_full().child(
                            v_flex()
                                .size_full()
                                .p(SPACE_XL)
                                .pr(px(10.))
                                .gap(SPACE_L)
                                .child(self.render_sentry(cx))
                                .child(self.render_checking(cx))
                                .child(self.render_general(cx))
                                .overflow_y_scrollbar(),
                        ),
                    )
                    .child(
                        v_flex()
                            .w(relative(0.5))
                            .h_full()
                            .p(SPACE_XL)
                            .pl(px(10.))
                            .gap(SPACE_L)
                            .child(self.render_claude(cx))
                            .child(self.render_projects(cx)),
                    ),
            )
            .child(self.render_footer(cx))
    }
}

fn text_field(
    text: String,
    placeholder: &'static str,
    window: &mut Window,
    cx: &mut Context<SettingsWindow>,
) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(text))
}

/// A field that takes digits only and steps within the range.
fn number_field(
    number: i32,
    range: RangeInclusive<i32>,
    window: &mut Window,
    cx: &mut Context<SettingsWindow>,
) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .validate(|text, _| text.chars().all(|character| character.is_ascii_digit()))
            .min(f64::from(*range.start()))
            .max(f64::from(*range.end()))
            .step(1.)
            .default_value(number.to_string())
    })
}

fn token_placeholder(has_token: bool) -> &'static str {
    if has_token {
        "Saved in the keychain"
    } else {
        "A token with event:read"
    }
}

/// A titled card. Its rows are added as children.
fn section(title: &'static str, cx: &App) -> Div {
    v_flex()
        .flex_shrink_0()
        .gap(SPACE_M)
        .p(SPACE_L)
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(title))
}

fn row(label: &'static str, control: impl IntoElement) -> Div {
    h_flex()
        .items_start()
        .gap(SPACE_M)
        .child(div().w(px(122.)).flex_shrink_0().pt(px(5.)).text_sm().child(label))
        .child(div().flex_1().min_w_0().child(control))
}

fn number_row(label: &'static str, field: &Entity<InputState>, unit: &'static str, cx: &App) -> Div {
    row(
        label,
        h_flex()
            .gap(SPACE_S)
            .child(
                div()
                    .w(px(130.))
                    .child(NumberInput::new(field).accessibility_label(label)),
            )
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(unit)),
    )
}
