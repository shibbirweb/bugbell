use std::ops::RangeInclusive;
use std::path::PathBuf;

use crate::actions::remember_views::IssueViews;
use crate::config::quiet_hours::{QuietHours, TimeOfDay};
use crate::config::settings::{
    OpenClaudeIn, Settings, clamp_issues_per_load, format_project_mappings, parse_project_mappings,
};
use crate::support::errors::AppError;

/// The Settings window's fields as the user typed them. The token is not part of it: it goes to the keychain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsForm {
    pub sentry_base_url: String,
    pub org_slug: String,
    pub poll_minutes: i32,
    pub snooze_minutes: i32,
    pub notify_changes: bool,
    pub has_quiet_hours: bool,
    pub quiet_from: String,
    pub quiet_to: String,
    pub claude_command: String,
    pub open_claude_in: OpenClaudeIn,
    pub start_at_login: bool,
    pub issues_per_load: i32,
    pub mapping_text: String,
}

pub fn form_from_settings(settings: &Settings) -> SettingsForm {
    SettingsForm {
        sentry_base_url: settings.sentry_base_url.clone(),
        org_slug: settings.org_slug.clone(),
        poll_minutes: i32::try_from(settings.poll_minutes).unwrap_or(i32::MAX),
        snooze_minutes: i32::try_from(settings.snooze_minutes).unwrap_or(i32::MAX),
        notify_changes: settings.notify_changes,
        has_quiet_hours: settings.quiet_hours.is_on,
        quiet_from: settings.quiet_hours.from.to_string(),
        quiet_to: settings.quiet_hours.to.to_string(),
        claude_command: settings.claude_command.clone(),
        open_claude_in: settings.open_claude_in,
        start_at_login: settings.start_at_login,
        issues_per_load: i32::try_from(settings.issues_per_load).unwrap_or(i32::MAX),
        mapping_text: format_project_mappings(&settings.projects),
    }
}

/// Checks the form and turns it into settings. A blank Sentry URL means sentry.io; minutes below 1 become 1; issues
/// per load are kept within 5 to 100. The form knows nothing of the Issue window's filters, so they are left empty.
pub fn settings_from_form(form: &SettingsForm) -> Result<Settings, AppError> {
    let mut sentry_base_url = form.sentry_base_url.trim().trim_end_matches('/').to_string();
    if sentry_base_url.is_empty() {
        sentry_base_url = Settings::default().sentry_base_url;
    }
    if !sentry_base_url.starts_with("https://") && !sentry_base_url.starts_with("http://") {
        return Err(AppError::InvalidSetting {
            setting: "Sentry URL".to_string(),
            message: "must start with https://".to_string(),
        });
    }
    let claude_command = form.claude_command.trim();
    if claude_command.is_empty() {
        return Err(AppError::InvalidSetting {
            setting: "Claude command".to_string(),
            message: "must not be empty".to_string(),
        });
    }
    let projects = parse_project_mappings(&form.mapping_text).map_err(|error| AppError::InvalidSetting {
        setting: "Projects".to_string(),
        message: error.to_string(),
    })?;
    Ok(Settings {
        sentry_base_url,
        org_slug: form.org_slug.trim().to_string(),
        poll_minutes: at_least_one_minute(form.poll_minutes),
        snooze_minutes: at_least_one_minute(form.snooze_minutes),
        notify_changes: form.notify_changes,
        quiet_hours: quiet_hours_from_form(form)?,
        claude_command: claude_command.to_string(),
        open_claude_in: form.open_claude_in,
        start_at_login: form.start_at_login,
        issues_per_load: clamp_issues_per_load(u32::try_from(form.issues_per_load).unwrap_or(0)),
        projects,
        issue_views: IssueViews::default(),
    })
}

/// Switched off, times that cannot be read become the usual ones, because their fields are hidden.
fn quiet_hours_from_form(form: &SettingsForm) -> Result<QuietHours, AppError> {
    let from = TimeOfDay::parse(&form.quiet_from);
    let to = TimeOfDay::parse(&form.quiet_to);
    let refusal = |message: &str| AppError::InvalidSetting {
        setting: "Quiet hours".to_string(),
        message: message.to_string(),
    };
    match (from, to) {
        (Some(from), Some(to)) if from != to || !form.has_quiet_hours => Ok(QuietHours {
            is_on: form.has_quiet_hours,
            from,
            to,
        }),
        (Some(_), Some(_)) => Err(refusal("must start and end at different times")),
        _ if form.has_quiet_hours => Err(refusal("must be times such as 20:00 and 09:00")),
        _ => Ok(QuietHours::default()),
    }
}

/// Reads a number field. Anything but a whole number in the range is refused, so a typing mistake is never saved as some
/// other number.
pub fn number_from_text(setting: &str, number_text: &str, range: RangeInclusive<i32>) -> Result<i32, AppError> {
    number_text
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|number| range.contains(number))
        .ok_or_else(|| AppError::InvalidSetting {
            setting: setting.to_string(),
            message: format!("must be a whole number from {} to {}", range.start(), range.end()),
        })
}

/// The first problem in the Projects lines, shown under the editor while the user types.
pub fn mapping_problem(mapping_text: &str) -> Option<String> {
    parse_project_mappings(mapping_text)
        .err()
        .map(|error| error.to_string())
}

/// The Open Claude in choices in the order the Settings window lists them.
pub fn open_claude_in_labels() -> Vec<&'static str> {
    OpenClaudeIn::all().into_iter().map(OpenClaudeIn::label).collect()
}

/// The list position of a choice, for the Settings window.
pub fn open_claude_in_index(open_claude_in: OpenClaudeIn) -> i32 {
    OpenClaudeIn::all()
        .into_iter()
        .position(|choice| choice == open_claude_in)
        .and_then(|position| i32::try_from(position).ok())
        .unwrap_or(0)
}

/// The choice at a list position; a position outside the list means the terminal.
pub fn open_claude_in_at(choice_index: i32) -> OpenClaudeIn {
    usize::try_from(choice_index)
        .ok()
        .and_then(|position| OpenClaudeIn::all().get(position).copied())
        .unwrap_or_default()
}

/// The token field is empty unless the user typed a new token; only then is the keychain written.
pub fn token_to_save(token_text: &str) -> Option<&str> {
    Some(token_text.trim()).filter(|token| !token.is_empty())
}

/// Mapped repo folders that do not exist, so the Settings window can warn before Start in terminal fails.
pub fn missing_repo_folders(settings: &Settings) -> Vec<PathBuf> {
    settings
        .projects
        .iter()
        .filter(|mapping| !mapping.repo_path.is_dir())
        .map(|mapping| mapping.repo_path.clone())
        .collect()
}

fn at_least_one_minute(minutes: i32) -> u32 {
    u32::try_from(minutes.max(1)).unwrap_or(1)
}
