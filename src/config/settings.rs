use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::actions::remember_views::IssueViews;
use crate::config::quiet_hours::QuietHours;
use crate::support::errors::AppError;
use crate::support::json_file::{read_json_or_default, write_json_atomic};

/// The contents of `settings.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub sentry_base_url: String,
    pub org_slug: String,
    pub poll_minutes: u32,
    pub snooze_minutes: u32,
    /// Also notify when a known issue comes back or gets worse.
    pub notify_changes: bool,
    pub quiet_hours: QuietHours,
    pub claude_command: String,
    pub open_claude_in: OpenClaudeIn,
    pub start_at_login: bool,
    pub issues_per_load: u32,
    pub projects: Vec<ProjectMapping>,
    /// The filters and the sort order of the Issue window's views. `save` leaves other people out of them.
    #[serde(
        skip_serializing_if = "IssueViews::is_default",
        deserialize_with = "views_or_default"
    )]
    pub issue_views: IssueViews,
}

/// Where the primary button of the Issue window opens Claude Code: a new terminal window or a new Claude Desktop
/// session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenClaudeIn {
    #[default]
    Terminal,
    ClaudeDesktop,
}

/// One Sentry project and the local repo folder Claude Code opens for its issues.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectMapping {
    pub sentry_project: String,
    pub repo_path: PathBuf,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            sentry_base_url: "https://sentry.io".to_string(),
            org_slug: String::new(),
            poll_minutes: 5,
            snooze_minutes: 30,
            notify_changes: true,
            quiet_hours: QuietHours::default(),
            claude_command: "claude".to_string(),
            open_claude_in: OpenClaudeIn::Terminal,
            start_at_login: false,
            issues_per_load: 10,
            projects: Vec::new(),
            issue_views: IssueViews::default(),
        }
    }
}

impl Settings {
    pub fn load(config_dir: &Path) -> Result<Settings, AppError> {
        let settings: Settings = read_json_or_default(&config_dir.join("settings.json"))?;
        Ok(settings.with_issues_per_load_in_range())
    }

    pub fn save(&self, config_dir: &Path) -> Result<(), AppError> {
        let settings = Settings {
            issue_views: self.issue_views.without_people(),
            ..self.clone().with_issues_per_load_in_range()
        };
        write_json_atomic(&config_dir.join("settings.json"), &settings)
    }

    fn with_issues_per_load_in_range(self) -> Settings {
        Settings {
            issues_per_load: clamp_issues_per_load(self.issues_per_load),
            ..self
        }
    }
}

/// Filters that cannot be read are dropped, so they never keep the other settings from loading.
fn views_or_default<'de, D: Deserializer<'de>>(deserializer: D) -> Result<IssueViews, D::Error> {
    let views = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(views).unwrap_or_default())
}

/// The Issue window lists 5 to 100 issues per load.
pub fn clamp_issues_per_load(issues_per_load: u32) -> u32 {
    issues_per_load.clamp(5, 100)
}

impl OpenClaudeIn {
    pub fn all() -> [OpenClaudeIn; 2] {
        [OpenClaudeIn::Terminal, OpenClaudeIn::ClaudeDesktop]
    }

    pub fn label(self) -> &'static str {
        match self {
            OpenClaudeIn::Terminal => "Terminal",
            OpenClaudeIn::ClaudeDesktop => "Claude Desktop",
        }
    }
}

/// Parses the Settings mapping text: one `sentry_project = /path/to/repo` per line, blank lines and `#` comments
/// ignored. Errors name the 1-based line number.
pub fn parse_project_mappings(mapping_text: &str) -> Result<Vec<ProjectMapping>, AppError> {
    let mut mappings = Vec::new();
    let mut first_line_by_project: HashMap<String, usize> = HashMap::new();
    for (index, raw_line) in mapping_text.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mapping = parse_mapping_line(line, line_number)?;
        if let Some(first_line_number) = first_line_by_project.get(&mapping.sentry_project) {
            return Err(AppError::InvalidMapping {
                line_number,
                message: format!(
                    "project {} is already mapped on line {first_line_number}",
                    mapping.sentry_project
                ),
            });
        }
        first_line_by_project.insert(mapping.sentry_project.clone(), line_number);
        mappings.push(mapping);
    }
    Ok(mappings)
}

/// The reverse of `parse_project_mappings`: one `sentry_project = /path/to/repo` per line.
pub fn format_project_mappings(mappings: &[ProjectMapping]) -> String {
    mappings
        .iter()
        .map(|mapping| format!("{} = {}", mapping.sentry_project, mapping.repo_path.display()))
        .collect::<Vec<String>>()
        .join("\n")
}

fn parse_mapping_line(line: &str, line_number: usize) -> Result<ProjectMapping, AppError> {
    let Some((project_part, path_part)) = line.split_once('=') else {
        return Err(AppError::InvalidMapping {
            line_number,
            message: "expected `sentry_project = /path/to/repo`".to_string(),
        });
    };
    let sentry_project = project_part.trim();
    let repo_path = path_part.trim();
    if sentry_project.is_empty() {
        return Err(AppError::InvalidMapping {
            line_number,
            message: "missing the Sentry project before `=`".to_string(),
        });
    }
    if repo_path.is_empty() {
        return Err(AppError::InvalidMapping {
            line_number,
            message: "missing the repo path after `=`".to_string(),
        });
    }
    Ok(ProjectMapping {
        sentry_project: sentry_project.to_string(),
        repo_path: PathBuf::from(repo_path),
    })
}
