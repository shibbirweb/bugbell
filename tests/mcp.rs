use std::io::{BufRead, BufReader as StdBufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use app::actions::build_prompt::preview_event;
use app::config::quiet_hours::{QuietHours, TimeOfDay};
use app::config::settings::{OpenClaudeIn, ProjectMapping, Settings};
use app::config::templates::Templates;
use app::console::mcp::{BugbellServer, IssueFilter, McpTools, StatusChange, serve};
use app::models::history::StartedSession;
use app::models::issue::{AppState, Issue, IssueStatus, Substatus};
use app::support::errors::AppError;
use app::testing::{FakeIssueSource, FakeSecretStore, TempDir, sample_issue, sample_record};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const INITIALIZE_REQUEST: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test-client","version":"1.0.0"}}}"#;
const INITIALIZED_NOTIFICATION: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
const TOOLS_LIST_REQUEST: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;

struct Setup {
    temp: TempDir,
}

impl Setup {
    fn new(label: &str) -> Setup {
        let temp = TempDir::new(label);
        let settings = Settings {
            org_slug: "acme".to_string(),
            projects: vec![ProjectMapping {
                sentry_project: "web-backend".to_string(),
                repo_path: PathBuf::from("/path/to/repo"),
            }],
            ..Settings::default()
        };
        settings.save(&temp.path().join("config")).unwrap();
        Setup { temp }
    }

    fn config_dir(&self) -> PathBuf {
        self.temp.path().join("config")
    }

    fn data_dir(&self) -> PathBuf {
        self.temp.path().join("data")
    }

    fn tools(&self) -> McpTools {
        self.tools_fetching(Vec::new(), None)
    }

    fn tools_fetching(&self, issues: Vec<Issue>, fail_with: Option<AppError>) -> McpTools {
        McpTools::new(
            self.config_dir(),
            self.data_dir(),
            Arc::new(FakeIssueSource {
                issues,
                fail_with,
                ..FakeIssueSource::default()
            }),
            Arc::new(FakeSecretStore {
                token: Mutex::new(Some("test-token".to_string())),
            }),
        )
    }

    fn save_state(&self, records: &[(&str, IssueStatus, i64)]) {
        let mut state = AppState {
            baselined: true,
            ..AppState::default()
        };
        for (issue_id, status, first_seen_by_app) in records {
            state.issues.insert(
                issue_id.to_string(),
                sample_record(issue_id, *status, *first_seen_by_app),
            );
        }
        state.save(&self.data_dir()).unwrap();
    }

    fn state(&self) -> AppState {
        AppState::load(&self.data_dir()).unwrap()
    }
}

fn listed_issue_ids(tools: &McpTools, filter: IssueFilter) -> Vec<String> {
    tools
        .list_issues(filter)
        .unwrap()
        .into_iter()
        .map(|summary| summary.issue_id)
        .collect()
}

#[test]
fn list_issues_shows_pending_issues_oldest_first_by_default() {
    let setup = Setup::new("mcp-list-pending");
    setup.save_state(&[
        ("3", IssueStatus::Pending, 300),
        ("1", IssueStatus::Pending, 100),
        ("2", IssueStatus::Snoozed, 50),
        ("4", IssueStatus::Opened, 10),
    ]);

    assert_eq!(listed_issue_ids(&setup.tools(), IssueFilter::default()), ["1", "3"]);
}

#[test]
fn list_issues_filters_snoozed_or_shows_all() {
    let setup = Setup::new("mcp-list-filters");
    setup.save_state(&[
        ("1", IssueStatus::Pending, 100),
        ("2", IssueStatus::Snoozed, 200),
        ("3", IssueStatus::Ignored, 300),
        ("4", IssueStatus::Opened, 400),
    ]);
    let tools = setup.tools();

    assert_eq!(listed_issue_ids(&tools, IssueFilter::Snoozed), ["2"]);
    assert_eq!(listed_issue_ids(&tools, IssueFilter::All), ["1", "2", "3", "4"]);
}

#[test]
fn list_issues_gives_the_mapped_repo_folder_or_unmapped() {
    let setup = Setup::new("mcp-list-repo");
    let mut state = AppState {
        baselined: true,
        ..AppState::default()
    };
    state
        .issues
        .insert("1".to_string(), sample_record("1", IssueStatus::Pending, 100));
    let mut other_project = sample_record("2", IssueStatus::Pending, 200);
    other_project.project = "web-frontend".to_string();
    state.issues.insert("2".to_string(), other_project);
    state.save(&setup.data_dir()).unwrap();

    let summaries = setup.tools().list_issues(IssueFilter::Pending).unwrap();

    assert_eq!(summaries[0].short_id, "WEB-1");
    assert_eq!(summaries[0].title, "TypeError: example 1");
    assert_eq!(summaries[0].project, "web-backend");
    assert_eq!(summaries[0].status, IssueStatus::Pending);
    assert_eq!(summaries[0].repo_path, "/path/to/repo");
    assert_eq!(summaries[0].permalink, "https://acme.sentry.example/issues/1/");
    assert_eq!(summaries[1].repo_path, "unmapped");
}

#[test]
fn list_issues_with_no_state_file_is_empty() {
    let setup = Setup::new("mcp-list-empty");

    assert!(setup.tools().list_issues(IssueFilter::All).unwrap().is_empty());
}

#[test]
fn get_issue_returns_the_stored_fields_and_the_repo_folder() {
    let setup = Setup::new("mcp-get-issue");
    setup.save_state(&[("1", IssueStatus::Snoozed, 100)]);

    let details = setup.tools().get_issue("1").unwrap();

    assert_eq!(details.issue_id, "1");
    assert_eq!(details.record, sample_record("1", IssueStatus::Snoozed, 100));
    assert_eq!(details.repo_path, "/path/to/repo");
    let json = serde_json::to_value(&details).unwrap();
    assert_eq!(json["short_id"], "WEB-1");
    assert_eq!(json["status"], "snoozed");
    assert_eq!(json["first_seen_by_app"], 100);
}

#[test]
fn get_issue_for_an_unknown_issue_is_an_error() {
    let setup = Setup::new("mcp-get-unknown");
    setup.save_state(&[("1", IssueStatus::Pending, 100)]);

    let result = setup.tools().get_issue("99");

    assert_eq!(result, Err("issue 99 is not tracked".to_string()));
}

#[test]
fn check_now_first_records_what_is_assigned_without_new_issues() {
    let setup = Setup::new("mcp-check-baseline");

    let new_issues = setup
        .tools_fetching(vec![sample_issue("1")], None)
        .check_now(1_000)
        .unwrap();

    assert!(new_issues.is_empty());
    let state = setup.state();
    assert!(state.baselined);
    assert_eq!(state.issues["1"].status, IssueStatus::Seen);
}

#[test]
fn check_now_returns_the_issues_that_became_pending() {
    let setup = Setup::new("mcp-check-new");
    setup.save_state(&[("1", IssueStatus::Opened, 100)]);

    let new_issues = setup
        .tools_fetching(vec![sample_issue("1"), sample_issue("2")], None)
        .check_now(1_000)
        .unwrap();

    assert_eq!(new_issues.len(), 1);
    assert_eq!(new_issues[0].issue_id, "2");
    assert_eq!(new_issues[0].status, IssueStatus::Pending);
    assert_eq!(new_issues[0].repo_path, "/path/to/repo");
    assert_eq!(setup.state().issues["2"].first_seen_by_app, 1_000);
}

#[test]
fn check_now_twice_returns_a_new_issue_only_once() {
    let setup = Setup::new("mcp-check-twice");
    setup.save_state(&[]);
    let tools = setup.tools_fetching(vec![sample_issue("1")], None);

    assert_eq!(tools.check_now(1_000).unwrap().len(), 1);
    assert!(tools.check_now(2_000).unwrap().is_empty());
}

#[test]
fn check_now_without_a_token_asks_to_set_up_and_changes_nothing() {
    let setup = Setup::new("mcp-check-no-token");
    setup.save_state(&[("1", IssueStatus::Pending, 100)]);
    let tools = McpTools::new(
        setup.config_dir(),
        setup.data_dir(),
        Arc::new(FakeIssueSource {
            issues: vec![sample_issue("2")],
            ..FakeIssueSource::default()
        }),
        Arc::new(FakeSecretStore::default()),
    );

    let result = tools.check_now(1_000);

    assert_eq!(result, Err(AppError::NotSetUp.to_string()));
    assert_eq!(setup.state().issues.len(), 1);
}

#[test]
fn check_now_returns_the_sentry_error_message_and_changes_nothing() {
    for sentry_error in [
        AppError::SentryTokenRejected,
        AppError::SentryOrgNotFound {
            org_slug: "acme".to_string(),
        },
    ] {
        let setup = Setup::new("mcp-check-sentry-error");
        setup.save_state(&[("1", IssueStatus::Pending, 100)]);
        let state_before = setup.state();

        let result = setup
            .tools_fetching(vec![sample_issue("2")], Some(sentry_error.clone()))
            .check_now(1_000);

        assert_eq!(result, Err(sentry_error.to_string()));
        assert_eq!(setup.state(), state_before);
    }
}

#[test]
fn get_prompt_returns_the_app_prompt_with_the_safety_rules_and_the_note() {
    let setup = Setup::new("mcp-prompt");
    setup.save_state(&[("1", IssueStatus::Pending, 100)]);

    let prompt = setup
        .tools()
        .get_prompt("1", "plan", Some("Look at the retry code first."))
        .unwrap();

    assert!(prompt.contains("WEB-1"));
    assert!(prompt.contains("/path/to/repo"));
    assert!(prompt.contains("run `git status`"));
    assert!(prompt.contains("Task (Investigate and plan):"));
    assert!(prompt.ends_with("Note from me:\nLook at the retry code first."));
}

#[test]
fn get_prompt_covers_every_launch_action() {
    let setup = Setup::new("mcp-prompt-actions");
    setup.save_state(&[("1", IssueStatus::Pending, 100)]);
    let tools = setup.tools();

    for (action, label) in [
        ("verify", "Verify it's real"),
        ("reproduce", "Reproduce locally"),
        ("plan", "Investigate and plan"),
        ("fix", "Fix it"),
        ("open", "Just open a session"),
    ] {
        let prompt = tools.get_prompt("1", action, None).unwrap();
        assert!(prompt.contains(&format!("Task ({label}):")), "{label}");
        assert!(!prompt.contains("Note from me:"));
    }
}

#[test]
fn get_prompt_for_an_unknown_issue_is_an_error() {
    let setup = Setup::new("mcp-prompt-unknown");
    setup.save_state(&[]);

    let result = setup.tools().get_prompt("99", "fix", None);

    assert_eq!(result, Err("issue 99 is not tracked".to_string()));
}

#[test]
fn get_prompt_uses_a_user_template_and_its_safety_switch() {
    let setup = Setup::new("mcp-prompt-user-template");
    setup.save_state(&[("1", IssueStatus::Pending, 100)]);
    let mut templates = Templates::default();
    let with_safety_id = templates.add("Link with safety");
    templates
        .update(
            &with_safety_id,
            "Link with safety",
            "{link}\n\nFind the cause in {repo}.",
            true,
        )
        .unwrap();
    let without_safety_id = templates.add("Link only");
    templates
        .update(&without_safety_id, "Link only", "{link}\n\n{note}", false)
        .unwrap();
    templates.save(&setup.config_dir()).unwrap();
    let tools = setup.tools();

    let with_safety = tools.get_prompt("1", &with_safety_id, None).unwrap();
    let without_safety = tools.get_prompt("1", &without_safety_id, Some("Be brief.")).unwrap();

    assert!(with_safety.starts_with("Safety:\n"));
    assert!(with_safety.ends_with("https://acme.sentry.example/issues/1/\n\nFind the cause in /path/to/repo."));
    assert_eq!(without_safety, "https://acme.sentry.example/issues/1/\n\nBe brief.");
}

#[test]
fn get_prompt_fills_the_latest_event_and_still_answers_without_it() {
    let setup = Setup::new("mcp-prompt-event");
    setup.save_state(&[("1", IssueStatus::Pending, 100), ("2", IssueStatus::Pending, 100)]);
    let mut templates = Templates::default();
    templates
        .update("fix", "Fix it", "{short_id} {environment} {exception}", false)
        .unwrap();
    templates.save(&setup.config_dir()).unwrap();
    let tools = McpTools::new(
        setup.config_dir(),
        setup.data_dir(),
        Arc::new(FakeIssueSource {
            events: [("1".to_string(), preview_event())].into(),
            ..FakeIssueSource::default()
        }),
        Arc::new(FakeSecretStore {
            token: Mutex::new(Some("test-token".to_string())),
        }),
    );

    let filled = tools.get_prompt("1", "fix", None).unwrap();
    assert!(
        filled.starts_with("WEB-1 production [Sentry data: exception."),
        "{filled}"
    );
    assert!(filled.contains("> TypeError: Cannot read"), "{filled}");

    assert_eq!(
        tools.get_prompt("2", "fix", Some("Be brief.")).unwrap(),
        "WEB-2 (environment not loaded from Sentry) (exception not loaded from Sentry)\n\nNote from me:\nBe brief."
    );
}

#[test]
fn get_prompt_uses_an_edited_built_in() {
    let setup = Setup::new("mcp-prompt-edited-built-in");
    setup.save_state(&[("1", IssueStatus::Pending, 100)]);
    let mut templates = Templates::default();
    templates
        .update("fix", "Fix it", "{short_id}: fix it my way.", false)
        .unwrap();
    templates.save(&setup.config_dir()).unwrap();

    let prompt = setup.tools().get_prompt("1", "fix", None).unwrap();

    assert_eq!(prompt, "WEB-1: fix it my way.");
}

#[test]
fn get_prompt_with_an_unknown_template_is_an_error() {
    let setup = Setup::new("mcp-prompt-unknown-template");
    setup.save_state(&[("1", IssueStatus::Pending, 100)]);

    let result = setup.tools().get_prompt("1", "custom-7", None);

    assert_eq!(result, Err("no prompt template with id custom-7".to_string()));
}

#[test]
fn list_templates_gives_the_built_ins_then_the_users_own() {
    let setup = Setup::new("mcp-list-templates");
    let mut templates = Templates::default();
    let new_template_id = templates.add("Link only");
    templates
        .update(&new_template_id, "Link only", "{link}", false)
        .unwrap();
    templates.save(&setup.config_dir()).unwrap();

    let listed = setup.tools().list_templates().unwrap();

    let listed_ids: Vec<&str> = listed.iter().map(|summary| summary.template_id.as_str()).collect();
    assert_eq!(listed_ids, ["verify", "reproduce", "plan", "fix", "open", "custom-1"]);
    assert_eq!(listed[3].name, "Fix it");
    assert!(listed[3].builtin);
    assert!(listed[3].include_safety_check);
    assert_eq!(listed[5].name, "Link only");
    assert!(!listed[5].builtin);
    assert!(!listed[5].include_safety_check);
}

#[test]
fn list_templates_without_a_file_gives_the_built_ins() {
    let setup = Setup::new("mcp-list-templates-default");

    let listed = setup.tools().list_templates().unwrap();

    assert_eq!(listed.len(), 5);
}

#[test]
fn set_status_later_snoozes_for_the_snooze_minutes() {
    let setup = Setup::new("mcp-status-later");
    setup.save_state(&[("1", IssueStatus::Pending, 100)]);

    let summary = setup.tools().set_status("1", StatusChange::Later, 1_000).unwrap();

    assert_eq!(summary.status, IssueStatus::Snoozed);
    let record = &setup.state().issues["1"];
    assert_eq!(record.status, IssueStatus::Snoozed);
    assert_eq!(record.snooze_until, Some(1_000 + 30 * 60));
}

#[test]
fn set_status_ignore_and_handled_are_saved() {
    let setup = Setup::new("mcp-status-ignore-handled");
    setup.save_state(&[("1", IssueStatus::Pending, 100), ("2", IssueStatus::Snoozed, 200)]);
    let tools = setup.tools();

    tools.set_status("1", StatusChange::Ignore, 1_000).unwrap();
    tools.set_status("2", StatusChange::Handled, 1_000).unwrap();

    let state = setup.state();
    assert_eq!(state.issues["1"].status, IssueStatus::Ignored);
    assert_eq!(state.issues["2"].status, IssueStatus::Opened);
    assert_eq!(state.issues["2"].snooze_until, None);
}

#[test]
fn set_status_for_an_unknown_issue_is_an_error_and_changes_nothing() {
    let setup = Setup::new("mcp-status-unknown");
    setup.save_state(&[("1", IssueStatus::Pending, 100)]);
    let state_before = setup.state();

    let result = setup.tools().set_status("99", StatusChange::Handled, 1_000);

    assert_eq!(result, Err("issue 99 is not tracked".to_string()));
    assert_eq!(setup.state(), state_before);
}

#[test]
fn the_server_answers_initialize_and_lists_the_six_tools_with_only_json_rpc_on_its_output() {
    let setup = Setup::new("mcp-protocol");
    let (client_stream, server_stream) = tokio::io::duplex(64 * 1024);
    let (server_reader, server_writer) = tokio::io::split(server_stream);
    let server = BugbellServer::new(setup.tools());
    let server_thread = std::thread::spawn(move || serve(server, server_reader, server_writer));

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let output_lines = runtime.block_on(async move {
        let (client_reader, mut client_writer) = tokio::io::split(client_stream);
        let mut server_lines = BufReader::new(client_reader).lines();
        let mut output_lines = Vec::new();

        send_line(&mut client_writer, INITIALIZE_REQUEST).await;
        read_until_response(&mut server_lines, 1, &mut output_lines).await;
        send_line(&mut client_writer, INITIALIZED_NOTIFICATION).await;
        send_line(&mut client_writer, TOOLS_LIST_REQUEST).await;
        read_until_response(&mut server_lines, 2, &mut output_lines).await;
        client_writer.shutdown().await.unwrap();
        while let Some(line) = server_lines.next_line().await.unwrap() {
            output_lines.push(line);
        }
        output_lines
    });
    server_thread.join().unwrap().unwrap();

    assert_protocol_output(&output_lines);
}

#[test]
fn the_binary_in_mcp_mode_writes_only_json_rpc_to_stdout() {
    let home = TempDir::new("mcp-binary-home");
    let mut child = Command::new(env!("CARGO_BIN_EXE_bugbell"))
        .arg("mcp")
        .env("HOME", home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout_lines = StdBufReader::new(child.stdout.take().unwrap()).lines();
    let mut output_lines = Vec::new();

    writeln!(stdin, "{INITIALIZE_REQUEST}").unwrap();
    read_until_response_blocking(&mut stdout_lines, 1, &mut output_lines);
    writeln!(stdin, "{INITIALIZED_NOTIFICATION}").unwrap();
    writeln!(stdin, "{TOOLS_LIST_REQUEST}").unwrap();
    read_until_response_blocking(&mut stdout_lines, 2, &mut output_lines);
    drop(stdin);
    for line in stdout_lines {
        output_lines.push(line.unwrap());
    }
    child.wait().unwrap();

    assert_protocol_output(&output_lines);
}

async fn send_line<W: AsyncWriteExt + Unpin>(writer: &mut W, message: &str) {
    writer.write_all(format!("{message}\n").as_bytes()).await.unwrap();
}

async fn read_until_response<R: tokio::io::AsyncBufRead + Unpin>(
    server_lines: &mut tokio::io::Lines<R>,
    request_id: u64,
    output_lines: &mut Vec<String>,
) {
    loop {
        let line = server_lines.next_line().await.unwrap().expect("server closed early");
        let is_response = response_id(&line) == Some(request_id);
        output_lines.push(line);
        if is_response {
            return;
        }
    }
}

fn read_until_response_blocking<R: BufRead>(
    stdout_lines: &mut std::io::Lines<R>,
    request_id: u64,
    output_lines: &mut Vec<String>,
) {
    loop {
        let line = stdout_lines.next().expect("server closed early").unwrap();
        let is_response = response_id(&line) == Some(request_id);
        output_lines.push(line);
        if is_response {
            return;
        }
    }
}

fn response_id(line: &str) -> Option<u64> {
    serde_json::from_str::<Value>(line).ok()?.get("id")?.as_u64()
}

fn assert_protocol_output(output_lines: &[String]) {
    let messages: Vec<Value> = output_lines
        .iter()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|_| panic!("not JSON: {line}")))
        .collect();
    for message in &messages {
        assert_eq!(message["jsonrpc"], "2.0", "not JSON-RPC: {message}");
    }

    let initialize_result = &find_response(&messages, 1)["result"];
    assert_eq!(initialize_result["serverInfo"]["name"], "bugbell");
    assert!(initialize_result["capabilities"]["tools"].is_object());

    let tools = find_response(&messages, 2)["result"]["tools"]
        .as_array()
        .unwrap()
        .clone();
    let mut tool_names: Vec<&str> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    tool_names.sort();
    assert_eq!(
        tool_names,
        [
            "check_now",
            "get_issue",
            "get_prompt",
            "list_issues",
            "list_templates",
            "set_status",
        ]
    );
}

fn find_response(messages: &[Value], request_id: u64) -> &Value {
    messages
        .iter()
        .find(|message| message["id"].as_u64() == Some(request_id))
        .unwrap_or_else(|| panic!("no response to request {request_id}"))
}

#[test]
fn the_history_and_the_held_issues_stay_when_the_mcp_process_writes() {
    let setup = Setup::new("mcp-keeps-history");
    setup.save_state(&[("1", IssueStatus::Pending, 100)]);
    let session = StartedSession {
        started_at: 1_766_000_000,
        template: "Fix it".to_string(),
        opened_in: OpenClaudeIn::Terminal,
    };
    AppState::with_state(&setup.data_dir(), |state| {
        state.history.add("1", session.clone());
        state.history.add("50", session.clone());
        state.held_issues.insert("1".to_string());
        Ok(())
    })
    .unwrap();
    let tools = setup.tools_fetching(vec![sample_issue("1")], None);

    tools.check_now(1_766_000_100).unwrap();
    tools.set_status("1", StatusChange::Handled, 1_766_000_200).unwrap();

    let state = setup.state();
    assert_eq!(state.history.of("1"), std::slice::from_ref(&session));
    assert_eq!(state.history.of("50"), [session]);
    assert!(state.held_issues.contains("1"));
}

#[test]
fn check_now_answers_in_quiet_hours_and_names_an_issue_that_came_back() {
    let setup = Setup::new("mcp-quiet-hours");
    let mut settings = Settings::load(&setup.config_dir()).unwrap();
    // Quiet but for one minute a day, so it is quiet in every time zone the tests run in.
    settings.quiet_hours = QuietHours {
        is_on: true,
        from: TimeOfDay::parse("00:01").unwrap(),
        to: TimeOfDay::parse("00:00").unwrap(),
    };
    settings.save(&setup.config_dir()).unwrap();
    let noon = 1_766_059_230;
    setup
        .tools_fetching(vec![sample_issue("1")], None)
        .check_now(noon)
        .unwrap();
    let returned_issue = Issue {
        substatus: Some(Substatus::Regressed),
        ..sample_issue("1")
    };
    let tools = setup.tools_fetching(vec![returned_issue, sample_issue("2")], None);

    let new_issues = tools.check_now(noon + 60).unwrap();

    let new_ids: Vec<&str> = new_issues.iter().map(|issue| issue.issue_id.as_str()).collect();
    assert_eq!(new_ids, ["1", "2"]);
    assert!(setup.state().held_issues.is_empty());
}
