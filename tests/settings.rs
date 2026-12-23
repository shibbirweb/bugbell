use std::fs;
use std::path::PathBuf;

use app::actions::filter_issues::{AssigneeFilter, FilterField, IssueFilters, IssueView, SeenFilter, SeenPeriod};
use app::actions::remember_views::{IssueViews, ViewChoices};
use app::actions::sort_issues::IssueSort;
use app::config::paths::AppPaths;
use app::config::settings::{OpenClaudeIn, ProjectMapping, Settings, format_project_mappings, parse_project_mappings};
use app::support::errors::AppError;
use app::testing::TempDir;

fn mapping(sentry_project: &str, repo_path: &str) -> ProjectMapping {
    ProjectMapping {
        sentry_project: sentry_project.to_string(),
        repo_path: PathBuf::from(repo_path),
    }
}

fn mapping_error_line(mapping_text: &str) -> usize {
    match parse_project_mappings(mapping_text) {
        Err(AppError::InvalidMapping { line_number, .. }) => line_number,
        other => panic!("expected a mapping error, got {other:?}"),
    }
}

#[test]
fn default_settings_match_the_documented_values() {
    let settings = Settings::default();

    assert_eq!(settings.sentry_base_url, "https://sentry.io");
    assert_eq!(settings.org_slug, "");
    assert_eq!(settings.poll_minutes, 5);
    assert_eq!(settings.snooze_minutes, 30);
    assert!(settings.notify_changes);
    assert!(!settings.quiet_hours.is_on);
    assert_eq!(settings.claude_command, "claude");
    assert_eq!(settings.open_claude_in, OpenClaudeIn::Terminal);
    assert!(!settings.start_at_login);
    assert_eq!(settings.issues_per_load, 10);
    assert!(settings.projects.is_empty());
}

#[test]
fn settings_round_trip_through_the_settings_file() {
    let config_dir = TempDir::new("settings-round-trip");
    let settings = Settings {
        org_slug: "acme".to_string(),
        poll_minutes: 10,
        projects: vec![mapping("web-backend", "/path/to/repo")],
        ..Settings::default()
    };

    settings.save(config_dir.path()).unwrap();
    let loaded = Settings::load(config_dir.path()).unwrap();

    assert_eq!(loaded, settings);
}

#[test]
fn settings_file_uses_the_documented_format() {
    let config_dir = TempDir::new("settings-format");
    let settings = Settings {
        projects: vec![mapping("web-backend", "/path/to/repo")],
        ..Settings::default()
    };

    settings.save(config_dir.path()).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(config_dir.path().join("settings.json")).unwrap()).unwrap();

    assert_eq!(
        saved,
        serde_json::json!({
            "sentry_base_url": "https://sentry.io",
            "org_slug": "",
            "poll_minutes": 5,
            "snooze_minutes": 30,
            "notify_changes": true,
            "quiet_hours": { "is_on": false, "from": "20:00", "to": "09:00" },
            "claude_command": "claude",
            "open_claude_in": "terminal",
            "start_at_login": false,
            "issues_per_load": 10,
            "projects": [
                { "sentry_project": "web-backend", "repo_path": "/path/to/repo" },
            ],
        })
    );
}

/// Filters as a user could choose them, with other people in several places.
fn filters_with_people() -> IssueFilters {
    let mut filters = IssueFilters {
        search_text: "robin".to_string(),
        assigned_to: vec![
            AssigneeFilter::Me,
            AssigneeFilter::Person {
                name: "Robin Vale".to_string(),
                email: "robin.vale@example.com".to_string(),
            },
            AssigneeFilter::Unassigned,
        ],
        last_seen: Some(SeenFilter::OlderThan(SeenPeriod::TwoWeeks)),
        first_seen: Some(SeenFilter::Within(SeenPeriod::Hour)),
        events_at_least: Some(10),
        users_at_least: Some(2),
        is_handled: Some(false),
        ..IssueFilters::default()
    };
    filters.toggle_value(FilterField::Priority, "high");
    filters.toggle_value(FilterField::Release, "shop@1.4.2");
    filters.toggle_value(FilterField::Url, "https://robin.vale@example.com/");
    filters.toggle_tag("server", "web-8");
    filters.toggle_tag("user.name", "robin");
    filters.toggle_tag("owner", "robin.vale@example.com");
    filters
}

#[test]
fn the_views_are_saved_without_other_people_and_load_back() {
    let config_dir = TempDir::new("settings-views");
    let mut settings = Settings::default();
    *settings.issue_views.choices_mut(IssueView::Everyone) = ViewChoices {
        filters: filters_with_people(),
        sort: IssueSort::MostEvents,
    };

    settings.save(config_dir.path()).unwrap();

    let settings_text = fs::read_to_string(config_dir.path().join("settings.json")).unwrap();
    assert!(!settings_text.contains("obin"), "{settings_text}");
    let loaded = Settings::load(config_dir.path()).unwrap();
    let everyone = loaded.issue_views.choices(IssueView::Everyone);
    assert_eq!(everyone.sort, IssueSort::MostEvents);
    let mut expected = filters_with_people();
    expected.search_text.clear();
    expected.assigned_to = vec![AssigneeFilter::Me, AssigneeFilter::Unassigned];
    expected.values.remove(&FilterField::Url);
    expected.tags.retain(|name, _| name == "server");
    assert_eq!(everyone.filters, expected);
    assert_eq!(loaded.issue_views.choices(IssueView::New), &ViewChoices::default());
}

#[test]
fn views_that_cannot_be_read_do_not_lose_the_other_settings() {
    let config_dir = TempDir::new("settings-odd-views");
    let settings_path = config_dir.path().join("settings.json");
    for views in [r#"{"new": {"sort": "by_color"}}"#, "[1]", "null"] {
        fs::write(
            &settings_path,
            format!(r#"{{"org_slug": "acme", "issue_views": {views}}}"#),
        )
        .unwrap();

        let settings = Settings::load(config_dir.path()).unwrap();

        assert_eq!(settings.org_slug, "acme");
        assert_eq!(settings.issue_views, IssueViews::default());
    }
}

#[test]
fn missing_settings_file_gives_the_defaults() {
    let config_dir = TempDir::new("settings-missing");

    let loaded = Settings::load(config_dir.path()).unwrap();

    assert_eq!(loaded, Settings::default());
}

#[test]
fn settings_file_with_missing_keys_fills_in_the_defaults() {
    let config_dir = TempDir::new("settings-partial");
    fs::write(config_dir.path().join("settings.json"), r#"{"org_slug": "acme"}"#).unwrap();

    let loaded = Settings::load(config_dir.path()).unwrap();

    assert_eq!(
        loaded,
        Settings {
            org_slug: "acme".to_string(),
            ..Settings::default()
        }
    );
}

#[test]
fn a_settings_file_from_before_open_claude_in_opens_claude_in_the_terminal() {
    let config_dir = TempDir::new("settings-open-claude-in-missing");
    fs::write(
        config_dir.path().join("settings.json"),
        r#"{"org_slug": "acme", "claude_command": "claude", "start_at_login": true, "projects": []}"#,
    )
    .unwrap();

    let loaded = Settings::load(config_dir.path()).unwrap();

    assert_eq!(loaded.open_claude_in, OpenClaudeIn::Terminal);
    assert!(loaded.start_at_login);
}

#[test]
fn a_settings_file_from_before_issues_per_load_lists_ten_issues_per_load() {
    let config_dir = TempDir::new("settings-issues-per-load-missing");
    fs::write(
        config_dir.path().join("settings.json"),
        r#"{"org_slug": "acme", "poll_minutes": 7, "open_claude_in": "claude_desktop", "projects": []}"#,
    )
    .unwrap();

    let loaded = Settings::load(config_dir.path()).unwrap();

    assert_eq!(loaded.issues_per_load, 10);
    assert_eq!(loaded.poll_minutes, 7);
    assert_eq!(loaded.open_claude_in, OpenClaudeIn::ClaudeDesktop);
}

#[test]
fn issues_per_load_is_kept_within_5_to_100_when_loading() {
    let config_dir = TempDir::new("settings-issues-per-load-load");
    let settings_file = config_dir.path().join("settings.json");

    fs::write(&settings_file, r#"{"issues_per_load": 2}"#).unwrap();
    assert_eq!(Settings::load(config_dir.path()).unwrap().issues_per_load, 5);

    fs::write(&settings_file, r#"{"issues_per_load": 500}"#).unwrap();
    assert_eq!(Settings::load(config_dir.path()).unwrap().issues_per_load, 100);

    fs::write(&settings_file, r#"{"issues_per_load": 25}"#).unwrap();
    assert_eq!(Settings::load(config_dir.path()).unwrap().issues_per_load, 25);
}

#[test]
fn issues_per_load_is_kept_within_5_to_100_when_saving() {
    let config_dir = TempDir::new("settings-issues-per-load-save");
    let saved_value = |issues_per_load: u32| {
        Settings {
            issues_per_load,
            ..Settings::default()
        }
        .save(config_dir.path())
        .unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(config_dir.path().join("settings.json")).unwrap()).unwrap();
        saved["issues_per_load"].clone()
    };

    assert_eq!(saved_value(0), serde_json::json!(5));
    assert_eq!(saved_value(101), serde_json::json!(100));
    assert_eq!(saved_value(5), serde_json::json!(5));
    assert_eq!(saved_value(100), serde_json::json!(100));
}

#[test]
fn claude_desktop_is_saved_as_claude_desktop_and_loads_back() {
    let config_dir = TempDir::new("settings-open-claude-in-desktop");
    let settings = Settings {
        open_claude_in: OpenClaudeIn::ClaudeDesktop,
        ..Settings::default()
    };

    settings.save(config_dir.path()).unwrap();
    let saved_text = fs::read_to_string(config_dir.path().join("settings.json")).unwrap();

    assert!(saved_text.contains(r#""open_claude_in": "claude_desktop""#));
    assert_eq!(Settings::load(config_dir.path()).unwrap(), settings);
}

#[test]
fn open_claude_in_choices_are_terminal_then_claude_desktop() {
    let labels: Vec<&str> = OpenClaudeIn::all().into_iter().map(OpenClaudeIn::label).collect();

    assert_eq!(labels, vec!["Terminal", "Claude Desktop"]);
}

#[test]
fn corrupt_settings_file_is_an_error_and_is_left_untouched() {
    let config_dir = TempDir::new("settings-corrupt");
    let settings_path = config_dir.path().join("settings.json");
    fs::write(&settings_path, "poll_minutes = 5").unwrap();

    let result = Settings::load(config_dir.path());

    assert!(matches!(result, Err(AppError::CorruptFile { .. })));
    assert_eq!(fs::read_to_string(&settings_path).unwrap(), "poll_minutes = 5");
}

#[test]
fn mapping_text_parses_and_skips_blank_lines_and_comments() {
    let mapping_text = "# Sentry project = repo folder\n\nweb-backend = /path/to/repo\n  web-frontend=/path/to/ui  \n";

    let mappings = parse_project_mappings(mapping_text).unwrap();

    assert_eq!(
        mappings,
        vec![
            mapping("web-backend", "/path/to/repo"),
            mapping("web-frontend", "/path/to/ui"),
        ]
    );
}

#[test]
fn empty_mapping_text_gives_no_mappings() {
    assert_eq!(parse_project_mappings("").unwrap(), Vec::new());
}

#[test]
fn mapping_line_without_equals_names_its_line() {
    assert_eq!(
        mapping_error_line("web-backend = /path/to/repo\n\nweb-frontend /path/to/ui"),
        3
    );
}

#[test]
fn mapping_line_without_project_names_its_line() {
    assert_eq!(mapping_error_line("# comment\n = /path/to/repo"), 2);
}

#[test]
fn mapping_line_without_path_names_its_line() {
    assert_eq!(mapping_error_line("web-backend ="), 1);
}

#[test]
fn project_mapped_twice_names_the_second_line() {
    let mapping_text = "web-backend = /path/to/repo\nweb-backend = /path/to/other";

    let result = parse_project_mappings(mapping_text);

    assert_eq!(
        result,
        Err(AppError::InvalidMapping {
            line_number: 2,
            message: "project web-backend is already mapped on line 1".to_string(),
        })
    );
}

#[test]
fn formatted_mappings_parse_back_to_the_same_list() {
    let mappings = vec![
        mapping("web-backend", "/path/to/repo"),
        mapping("web-frontend", "/path/with spaces/ui"),
    ];

    let mapping_text = format_project_mappings(&mappings);

    assert_eq!(
        mapping_text,
        "web-backend = /path/to/repo\nweb-frontend = /path/with spaces/ui"
    );
    assert_eq!(parse_project_mappings(&mapping_text).unwrap(), mappings);
}

#[test]
fn app_folders_resolve_with_the_bundle_identifier() {
    let app_paths = AppPaths::resolve().unwrap();

    assert!(app_paths.config_dir.is_absolute());
    assert!(app_paths.data_dir.is_absolute());
    assert_eq!(app_paths.prompts_dir(), app_paths.data_dir.join("prompts"));
    if cfg!(target_os = "macos") {
        let expected_suffix = PathBuf::from("Library/Application Support/io.github.shibbirweb.bugbell");
        assert!(
            app_paths.config_dir.ends_with(&expected_suffix),
            "{:?}",
            app_paths.config_dir
        );
        assert_eq!(app_paths.data_dir, app_paths.config_dir);
    }
}

#[test]
fn quiet_hours_load_back_and_a_time_that_is_none_is_reported() {
    let config_dir = TempDir::new("settings-quiet-hours");
    let settings_file = config_dir.path().join("settings.json");
    fs::write(
        &settings_file,
        r#"{"notify_changes": false, "quiet_hours": {"is_on": true, "from": "22:30"}}"#,
    )
    .unwrap();

    let loaded = Settings::load(config_dir.path()).unwrap();

    assert!(!loaded.notify_changes);
    assert!(loaded.quiet_hours.is_on);
    assert_eq!(loaded.quiet_hours.from.to_string(), "22:30");
    assert_eq!(loaded.quiet_hours.to.to_string(), "09:00");
    loaded.save(config_dir.path()).unwrap();
    assert_eq!(Settings::load(config_dir.path()).unwrap(), loaded);

    fs::write(&settings_file, r#"{"quiet_hours": {"from": "25:00"}}"#).unwrap();
    let error = Settings::load(config_dir.path()).unwrap_err();
    assert!(error.to_string().contains("25:00"), "{error}");
}
