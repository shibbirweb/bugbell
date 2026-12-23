use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ErrorData as McpError, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::actions::build_prompt::{append_note, uses_latest_event};
use crate::actions::take_issue_action::find_repo_path;
use crate::config::paths::AppPaths;
use crate::config::settings::Settings;
use crate::config::templates::{PromptTemplate, Templates};
use crate::models::issue::{AppState, Issue, IssueRecord, IssueStatus};
use crate::services::claude_desktop::DesktopLauncher;
use crate::services::keychain::{Keychain, SecretStore};
use crate::services::notifier::Notifier;
use crate::services::opener::LinkOpener;
use crate::services::sentry::{IssueSource, SentryClient};
use crate::services::terminal::Launcher;
use crate::services::watcher::{Watcher, WatcherServices, fetch_latest_event};
use crate::support::action::Action;
use crate::support::errors::AppError;

/// `bugbell mcp`: an MCP server on stdin and stdout over the app's own state, settings and keychain token. Stdout
/// carries only the protocol; errors go to stderr.
pub fn run() -> ExitCode {
    match serve_stdio() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("bugbell mcp: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Serves MCP over any byte stream until the client closes it.
pub fn serve<R, W>(server: BugbellServer, reader: R, writer: W) -> Result<(), String>
where
    R: AsyncRead + Send + Unpin + 'static,
    W: AsyncWrite + Send + Unpin + 'static,
{
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime.block_on(async move {
        let running_server = server
            .serve((reader, writer))
            .await
            .map_err(|error| error.to_string())?;
        running_server.waiting().await.map_err(|error| error.to_string())?;
        Ok(())
    })
}

fn serve_stdio() -> Result<(), String> {
    let paths = AppPaths::resolve().map_err(|error| error.to_string())?;
    let tools = McpTools::new(
        paths.config_dir,
        paths.data_dir,
        Arc::new(SentryClient::new()),
        Arc::new(Keychain::new()),
    );
    let (stdin, stdout) = rmcp::transport::stdio();
    serve(BugbellServer::new(tools), stdin, stdout)
}

/// Which issues `list_issues` returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum IssueFilter {
    #[default]
    Pending,
    Snoozed,
    All,
}

/// The statuses `set_status` can give an issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum StatusChange {
    Later,
    Ignore,
    Handled,
}

/// One issue as `list_issues`, `check_now` and `set_status` return it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IssueSummary {
    pub short_id: String,
    pub issue_id: String,
    pub title: String,
    pub project: String,
    pub status: IssueStatus,
    pub repo_path: String,
    pub permalink: String,
}

/// One prompt template as `list_templates` returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TemplateSummary {
    pub template_id: String,
    pub name: String,
    pub builtin: bool,
    pub include_safety_check: bool,
}

/// Everything the app stores about one issue, plus its mapped repo folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IssueDetails {
    pub issue_id: String,
    #[serde(flatten)]
    pub record: IssueRecord,
    pub repo_path: String,
}

/// The tools behind the MCP server, as plain functions. Settings are read again on every call, so a change made in
/// the tray app applies at once. No tool opens a terminal, changes Sentry or returns the token.
pub struct McpTools {
    config_dir: PathBuf,
    data_dir: PathBuf,
    watcher: Mutex<Watcher>,
    issue_source: Arc<dyn IssueSource + Send + Sync>,
    secret_store: Arc<dyn SecretStore + Send + Sync>,
    new_issues: Arc<NewIssueCollector>,
}

impl McpTools {
    pub fn new(
        config_dir: PathBuf,
        data_dir: PathBuf,
        issue_source: Arc<dyn IssueSource + Send + Sync>,
        secret_store: Arc<dyn SecretStore + Send + Sync>,
    ) -> McpTools {
        let new_issues = Arc::new(NewIssueCollector::default());
        let services = WatcherServices {
            issue_source: issue_source.clone(),
            secret_store: secret_store.clone(),
            notifier: new_issues.clone(),
            launcher: Arc::new(NoTerminal),
            desktop_launcher: Arc::new(NoTerminal),
            link_opener: Arc::new(NoTerminal),
        };
        McpTools {
            config_dir,
            watcher: Mutex::new(Watcher::new(data_dir.clone(), Settings::default(), services).without_quiet_hours()),
            data_dir,
            issue_source,
            secret_store,
            new_issues,
        }
    }

    pub fn list_issues(&self, filter: IssueFilter) -> Result<Vec<IssueSummary>, String> {
        let settings = self.load_settings()?;
        let state = AppState::load(&self.data_dir).map_err(|error| error.to_string())?;
        let mut listed: Vec<(&String, &IssueRecord)> = state
            .issues
            .iter()
            .filter(|(_, record)| is_listed(filter, record.status))
            .collect();
        listed.sort_by(|left, right| {
            left.1
                .first_seen_by_app
                .cmp(&right.1.first_seen_by_app)
                .then_with(|| left.0.cmp(right.0))
        });
        Ok(listed
            .into_iter()
            .map(|(issue_id, record)| summarize(issue_id, record, &settings))
            .collect())
    }

    pub fn get_issue(&self, issue_id: &str) -> Result<IssueDetails, String> {
        let settings = self.load_settings()?;
        let state = AppState::load(&self.data_dir).map_err(|error| error.to_string())?;
        let Some(record) = state.issues.get(issue_id) else {
            return Err(unknown_issue(issue_id));
        };
        Ok(IssueDetails {
            issue_id: issue_id.to_string(),
            record: record.clone(),
            repo_path: repo_path_text(&settings, &record.project),
        })
    }

    /// One fetch and reconcile with the app's rules (the first one only records what is already assigned). Returns
    /// the issues that became pending; this process shows no desktop notification.
    pub fn check_now(&self, now: i64) -> Result<Vec<IssueSummary>, String> {
        let settings = self.load_settings()?;
        let mut watcher = self.watcher_with(settings.clone());
        let fetched = watcher.fetch_now().map_err(|error| error.to_string())?;
        self.new_issues.take();
        let outcome = watcher.apply_poll(Ok(fetched), now);
        let new_issues = self.new_issues.take();
        if let Some(message) = outcome.last_error {
            return Err(message);
        }
        let state = AppState::load(&self.data_dir).map_err(|error| error.to_string())?;
        Ok(new_issues
            .iter()
            .filter_map(|issue| {
                state
                    .issues
                    .get(&issue.id)
                    .map(|record| summarize(&issue.id, record, &settings))
            })
            .collect())
    }

    /// The exact prompt the app would send with this template (a built-in id such as `fix`, or one of the user's
    /// own), with the safety rules unless the template turns them off, and the optional note. A template that uses the
    /// latest event asks Sentry for it; when that fails the prompt says that the event is not loaded.
    pub fn get_prompt(&self, issue_id: &str, template_id: &str, note: Option<&str>) -> Result<String, String> {
        let settings = self.load_settings()?;
        let templates = self.load_templates()?;
        let needs_event = templates
            .find(template_id)
            .is_ok_and(|template| uses_latest_event(&template.body));
        let mut watcher = self.watcher_with(settings.clone());
        watcher.update_templates(templates);
        let mut prompt = watcher
            .template_preview(issue_id, template_id, None)
            .map_err(|error| error.to_string())?;
        if needs_event
            && let Ok(event) = fetch_latest_event(
                self.issue_source.as_ref(),
                self.secret_store.as_ref(),
                &settings,
                issue_id,
            )
        {
            prompt = watcher
                .template_preview(issue_id, template_id, Some(&event))
                .map_err(|error| error.to_string())?;
        }
        Ok(append_note(&prompt, note))
    }

    /// The templates `get_prompt` accepts, built-ins first, in the order the Issue window lists them.
    pub fn list_templates(&self) -> Result<Vec<TemplateSummary>, String> {
        let templates = self.load_templates()?;
        Ok(templates.templates.iter().map(summarize_template).collect())
    }

    pub fn set_status(&self, issue_id: &str, status: StatusChange, now: i64) -> Result<IssueSummary, String> {
        let settings = self.load_settings()?;
        let record = AppState::with_state(&self.data_dir, |state| {
            state.mark(issue_id, status_action(status), now, settings.snooze_minutes)?;
            Ok(state.issues[issue_id].clone())
        })
        .map_err(|error| error.to_string())?;
        Ok(summarize(issue_id, &record, &settings))
    }

    fn load_settings(&self) -> Result<Settings, String> {
        Settings::load(&self.config_dir).map_err(|error| error.to_string())
    }

    fn load_templates(&self) -> Result<Templates, String> {
        Templates::load(&self.config_dir).map_err(|error| error.to_string())
    }

    fn watcher_with(&self, settings: Settings) -> MutexGuard<'_, Watcher> {
        let mut watcher = self.watcher.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        watcher.update_settings(settings);
        watcher
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListIssuesParams {
    /// pending (the default), snoozed, or all
    #[serde(default)]
    pub status: Option<IssueFilter>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct IssueParams {
    /// The Sentry issue id (the issue_id field of list_issues)
    pub issue_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PromptParams {
    /// The Sentry issue id (the issue_id field of list_issues)
    pub issue_id: String,
    /// A template id from list_templates: verify, reproduce, plan, fix, open, or one of the user's own
    pub action: String,
    /// Optional note from the user, added at the end of the prompt
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StatusParams {
    /// The Sentry issue id (the issue_id field of list_issues)
    pub issue_id: String,
    /// later (snooze), ignore, or handled
    pub status: StatusChange,
}

/// The MCP face of `McpTools`: tool results are JSON text, and a failure is a tool error with the app's message.
#[derive(Clone)]
pub struct BugbellServer {
    tools: Arc<McpTools>,
    tool_router: ToolRouter<BugbellServer>,
}

#[tool_router]
impl BugbellServer {
    pub fn new(tools: McpTools) -> BugbellServer {
        BugbellServer {
            tools: Arc::new(tools),
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "List the Sentry issues assigned to you that Bugbell tracks: short id, issue id, title, \
                          project, status, mapped repo folder (or \"unmapped\") and permalink. Reads the saved state; \
                          call check_now first to ask Sentry."
    )]
    fn list_issues(&self, Parameters(params): Parameters<ListIssuesParams>) -> Result<CallToolResult, McpError> {
        Ok(json_result(self.tools.list_issues(params.status.unwrap_or_default())))
    }

    #[tool(description = "Everything Bugbell stores about one issue, plus its mapped repo folder.")]
    fn get_issue(&self, Parameters(params): Parameters<IssueParams>) -> Result<CallToolResult, McpError> {
        Ok(json_result(self.tools.get_issue(&params.issue_id)))
    }

    #[tool(
        description = "Ask Sentry now for the unresolved issues assigned to you and update Bugbell's list with \
                          the same rules as the menu bar app. Returns the issues that became pending."
    )]
    fn check_now(&self) -> Result<CallToolResult, McpError> {
        Ok(json_result(self.tools.check_now(unix_now())))
    }

    #[tool(
        description = "The prompt Bugbell would start Claude Code with for an issue and a prompt template: a \
                          built-in action (verify, reproduce, plan, fix or open) or a template id from \
                          list_templates, filled from the issue, with the safety rules unless the template turns \
                          them off. Follow it in this session."
    )]
    fn get_prompt(&self, Parameters(params): Parameters<PromptParams>) -> Result<CallToolResult, McpError> {
        let prompt = self
            .tools
            .get_prompt(&params.issue_id, &params.action, params.note.as_deref());
        Ok(text_result(prompt))
    }

    #[tool(
        description = "The prompt templates get_prompt accepts: id, name, whether it is built in, and whether it \
                          adds the safety rules. Built-ins come first, then the user's own templates."
    )]
    fn list_templates(&self) -> Result<CallToolResult, McpError> {
        Ok(json_result(self.tools.list_templates()))
    }

    #[tool(
        description = "Set an issue's status in Bugbell: later (snooze), ignore, or handled (listed as opened). \
                          Changes nothing in Sentry."
    )]
    fn set_status(&self, Parameters(params): Parameters<StatusParams>) -> Result<CallToolResult, McpError> {
        Ok(json_result(self.tools.set_status(
            &params.issue_id,
            params.status,
            unix_now(),
        )))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for BugbellServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("bugbell", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Bugbell tracks the Sentry issues assigned to the user. Use check_now or list_issues to see what is \
                 new, list_templates and get_prompt to get the task for an issue, and set_status handled once the \
                 user confirms the work started. Bugbell only reads from Sentry.",
            )
    }
}

/// Keeps the issues a poll would notify, so `check_now` can return them instead of showing a notification.
#[derive(Default)]
struct NewIssueCollector {
    issues: Mutex<Vec<Issue>>,
}

impl NewIssueCollector {
    fn take(&self) -> Vec<Issue> {
        std::mem::take(&mut *self.issues.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }
}

impl Notifier for NewIssueCollector {
    fn notify_new(&self, issues: &[Issue]) -> Result<(), AppError> {
        self.issues
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .extend_from_slice(issues);
        Ok(())
    }
}

/// The MCP mode never opens a terminal, Claude Desktop or the browser: Claude works in the session that called the tool.
struct NoTerminal;

impl Launcher for NoTerminal {
    fn open(&self, _repo_path: &Path, _prompt_file: &Path, _claude_command: &str) -> Result<(), AppError> {
        Err(AppError::NoTerminal)
    }
}

impl DesktopLauncher for NoTerminal {
    fn open(&self, _repo_path: &Path, _prompt: &str) -> Result<(), AppError> {
        Err(AppError::NoTerminal)
    }
}

impl LinkOpener for NoTerminal {
    fn open(&self, link: &str) -> Result<(), AppError> {
        Err(AppError::InvalidLink { link: link.to_string() })
    }
}

fn is_listed(filter: IssueFilter, status: IssueStatus) -> bool {
    match filter {
        IssueFilter::Pending => status == IssueStatus::Pending,
        IssueFilter::Snoozed => status == IssueStatus::Snoozed,
        IssueFilter::All => true,
    }
}

/// Handled saves what the app records once a session was opened for the issue, which the Issue window calls Opened.
fn status_action(status: StatusChange) -> Action {
    match status {
        StatusChange::Later => Action::Later,
        StatusChange::Ignore => Action::Ignore,
        StatusChange::Handled => Action::OpenSession,
    }
}

fn summarize(issue_id: &str, record: &IssueRecord, settings: &Settings) -> IssueSummary {
    IssueSummary {
        short_id: record.short_id.clone(),
        issue_id: issue_id.to_string(),
        title: record.title.clone(),
        project: record.project.clone(),
        status: record.status,
        repo_path: repo_path_text(settings, &record.project),
        permalink: record.permalink.clone(),
    }
}

fn summarize_template(template: &PromptTemplate) -> TemplateSummary {
    TemplateSummary {
        template_id: template.id.clone(),
        name: template.name.clone(),
        builtin: template.builtin,
        include_safety_check: template.include_safety_check,
    }
}

fn repo_path_text(settings: &Settings, project: &str) -> String {
    match find_repo_path(settings, project) {
        Some(repo_path) => repo_path.display().to_string(),
        None => "unmapped".to_string(),
    }
}

fn unknown_issue(issue_id: &str) -> String {
    AppError::UnknownIssue {
        issue_id: issue_id.to_string(),
    }
    .to_string()
}

fn json_result<T: Serialize>(result: Result<T, String>) -> CallToolResult {
    text_result(result.and_then(|value| serde_json::to_string_pretty(&value).map_err(|error| error.to_string())))
}

fn text_result(result: Result<String, String>) -> CallToolResult {
    match result {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
        Err(message) => CallToolResult::error(vec![ContentBlock::text(message)]),
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}
