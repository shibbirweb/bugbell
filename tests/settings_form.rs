use std::fs;
use std::path::PathBuf;

use app::actions::remember_views::IssueViews;
use app::actions::settings_form::{
    SettingsForm, form_from_settings, mapping_problem, missing_repo_folders, number_from_text, open_claude_in_at,
    open_claude_in_index, open_claude_in_labels, settings_from_form, token_to_save,
};
use app::config::quiet_hours::{QuietHours, TimeOfDay};
use app::config::settings::{OpenClaudeIn, ProjectMapping, Settings};
use app::support::errors::AppError;
use app::testing::TempDir;

fn filled_form() -> SettingsForm {
    SettingsForm {
        sentry_base_url: " https://sentry.example/ ".to_string(),
        org_slug: " acme ".to_string(),
        poll_minutes: 10,
        snooze_minutes: 45,
        notify_changes: false,
        has_quiet_hours: true,
        quiet_from: " 22:30 ".to_string(),
        quiet_to: "7:00".to_string(),
        claude_command: " claude ".to_string(),
        open_claude_in: OpenClaudeIn::ClaudeDesktop,
        start_at_login: true,
        issues_per_load: 25,
        mapping_text: "web-backend = /path/to/repo\n\n# a comment\napi = /path/to/api".to_string(),
    }
}

#[test]
fn a_filled_form_becomes_trimmed_settings() {
    let settings = settings_from_form(&filled_form()).unwrap();

    assert_eq!(
        settings,
        Settings {
            sentry_base_url: "https://sentry.example".to_string(),
            org_slug: "acme".to_string(),
            poll_minutes: 10,
            snooze_minutes: 45,
            notify_changes: false,
            quiet_hours: QuietHours {
                is_on: true,
                from: TimeOfDay::parse("22:30").unwrap(),
                to: TimeOfDay::parse("07:00").unwrap(),
            },
            claude_command: "claude".to_string(),
            open_claude_in: OpenClaudeIn::ClaudeDesktop,
            start_at_login: true,
            issues_per_load: 25,
            projects: vec![
                ProjectMapping {
                    sentry_project: "web-backend".to_string(),
                    repo_path: PathBuf::from("/path/to/repo"),
                },
                ProjectMapping {
                    sentry_project: "api".to_string(),
                    repo_path: PathBuf::from("/path/to/api"),
                },
            ],
            issue_views: IssueViews::default(),
        }
    );
}

#[test]
fn saved_settings_fill_the_form_and_come_back_unchanged() {
    let settings = settings_from_form(&filled_form()).unwrap();

    let form = form_from_settings(&settings);

    assert_eq!(form.mapping_text, "web-backend = /path/to/repo\napi = /path/to/api");
    assert_eq!(settings_from_form(&form), Ok(settings));
}

#[test]
fn a_blank_sentry_url_means_sentry_io_and_minutes_are_at_least_one() {
    let form = SettingsForm {
        sentry_base_url: "  ".to_string(),
        poll_minutes: 0,
        snooze_minutes: -5,
        ..filled_form()
    };

    let settings = settings_from_form(&form).unwrap();

    assert_eq!(settings.sentry_base_url, "https://sentry.io");
    assert_eq!(settings.poll_minutes, 1);
    assert_eq!(settings.snooze_minutes, 1);
}

#[test]
fn issues_per_load_from_the_form_is_kept_within_5_to_100() {
    let issues_per_load_for = |typed_value: i32| {
        let form = SettingsForm {
            issues_per_load: typed_value,
            ..filled_form()
        };
        settings_from_form(&form).unwrap().issues_per_load
    };

    assert_eq!(issues_per_load_for(-3), 5);
    assert_eq!(issues_per_load_for(4), 5);
    assert_eq!(issues_per_load_for(5), 5);
    assert_eq!(issues_per_load_for(40), 40);
    assert_eq!(issues_per_load_for(100), 100);
    assert_eq!(issues_per_load_for(1000), 100);
}

#[test]
fn a_new_form_lists_ten_issues_per_load() {
    let form = form_from_settings(&Settings::default());

    assert_eq!(form.issues_per_load, 10);
    assert_eq!(settings_from_form(&form).unwrap().issues_per_load, 10);
}

#[test]
fn a_sentry_url_without_http_is_refused() {
    let form = SettingsForm {
        sentry_base_url: "sentry.example".to_string(),
        ..filled_form()
    };

    assert_eq!(
        settings_from_form(&form),
        Err(AppError::InvalidSetting {
            setting: "Sentry URL".to_string(),
            message: "must start with https://".to_string(),
        })
    );
}

#[test]
fn an_empty_claude_command_is_refused() {
    let form = SettingsForm {
        claude_command: " ".to_string(),
        ..filled_form()
    };

    assert!(matches!(
        settings_from_form(&form),
        Err(AppError::InvalidSetting { setting, .. }) if setting == "Claude command"
    ));
}

#[test]
fn a_bad_mapping_line_names_the_line() {
    let form = SettingsForm {
        mapping_text: "web-backend = /path/to/repo\nno equals sign here".to_string(),
        ..filled_form()
    };

    let Err(error) = settings_from_form(&form) else {
        panic!("expected a mapping error");
    };
    assert!(error.to_string().starts_with("Projects: line 2:"));
}

#[test]
fn only_a_typed_token_is_saved() {
    assert_eq!(token_to_save(""), None);
    assert_eq!(token_to_save("   "), None);
    assert_eq!(token_to_save(" test-token \n"), Some("test-token"));
}

#[test]
fn missing_repo_folders_are_listed() {
    let temp = TempDir::new("settings-form-folders");
    fs::create_dir_all(temp.path().join("repo")).unwrap();
    let settings = Settings {
        projects: vec![
            ProjectMapping {
                sentry_project: "web-backend".to_string(),
                repo_path: temp.path().join("repo"),
            },
            ProjectMapping {
                sentry_project: "api".to_string(),
                repo_path: temp.path().join("gone"),
            },
        ],
        ..Settings::default()
    };

    assert_eq!(missing_repo_folders(&settings), vec![temp.path().join("gone")]);
}

#[test]
fn open_claude_in_is_a_list_of_terminal_and_claude_desktop() {
    assert_eq!(open_claude_in_labels(), vec!["Terminal", "Claude Desktop"]);
    assert_eq!(open_claude_in_index(OpenClaudeIn::Terminal), 0);
    assert_eq!(open_claude_in_index(OpenClaudeIn::ClaudeDesktop), 1);
    assert_eq!(open_claude_in_at(0), OpenClaudeIn::Terminal);
    assert_eq!(open_claude_in_at(1), OpenClaudeIn::ClaudeDesktop);
}

#[test]
fn an_unknown_open_claude_in_position_means_the_terminal() {
    assert_eq!(open_claude_in_at(-1), OpenClaudeIn::Terminal);
    assert_eq!(open_claude_in_at(7), OpenClaudeIn::Terminal);
}

#[test]
fn a_new_form_keeps_the_terminal_default() {
    let form = form_from_settings(&Settings::default());

    assert_eq!(form.open_claude_in, OpenClaudeIn::Terminal);
    assert_eq!(
        settings_from_form(&form).unwrap().open_claude_in,
        OpenClaudeIn::Terminal
    );
}

#[test]
fn mapping_problem_names_the_first_bad_line_while_typing() {
    assert_eq!(
        mapping_problem("web-backend = /path/to/repo\n# a comment\n\napi = /path/to/api"),
        None
    );
    assert_eq!(mapping_problem(""), None);
    let problem = mapping_problem("web-backend = /path/to/repo\nno equals sign here").unwrap();
    assert!(problem.starts_with("line 2:"), "{problem}");
}

#[test]
fn a_number_field_takes_only_whole_numbers_in_its_range() {
    assert_eq!(number_from_text("Check every", " 15 ", 1..=1440).unwrap(), 15);
    assert_eq!(number_from_text("Check every", "1", 1..=1440).unwrap(), 1);
    assert_eq!(number_from_text("Check every", "1440", 1..=1440).unwrap(), 1440);
    for number_text in ["", "0", "1441", "1.5", "-3", "ten", "99999999999"] {
        let error = number_from_text("Check every", number_text, 1..=1440).unwrap_err();
        assert!(
            error.to_string().contains("Check every") && error.to_string().contains("from 1 to 1440"),
            "{error}"
        );
    }
}

#[test]
fn quiet_hours_need_two_different_times_only_while_they_are_on() {
    let quiet_hours_for = |has_quiet_hours: bool, quiet_from: &str, quiet_to: &str| {
        let form = SettingsForm {
            has_quiet_hours,
            quiet_from: quiet_from.to_string(),
            quiet_to: quiet_to.to_string(),
            ..filled_form()
        };
        settings_from_form(&form).map(|settings| settings.quiet_hours)
    };

    for (quiet_from, quiet_to) in [("20:00", "20:00"), ("20:00", ""), ("8 pm", "09:00"), ("24:00", "09:00")] {
        let error = quiet_hours_for(true, quiet_from, quiet_to).unwrap_err();
        assert!(error.to_string().contains("Quiet hours"), "{error}");
        assert!(!quiet_hours_for(false, quiet_from, quiet_to).unwrap().is_on);
    }
    assert_eq!(quiet_hours_for(false, "20:00", ""), Ok(QuietHours::default()));
    let kept_times = quiet_hours_for(false, "22:30", "07:00").unwrap();
    assert_eq!(kept_times.from.to_string(), "22:30");
}
