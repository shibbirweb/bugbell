use std::fs;
use std::path::Path;

use app::actions::build_prompt::append_note;
use app::actions::build_prompt::{
    PlaceholderGroup, action_instructions, placeholders, preview_event, preview_issue, preview_note, preview_repo_path,
    preview_value, render, render_for_editing, safety_rules, unknown_placeholders,
};
use app::actions::template_form::{placeholder_warning, preview_template, variable_rows};
use app::config::templates::{PromptTemplate, Templates};
use app::models::issue::Issue;
use app::support::action::Action;
use app::support::errors::AppError;
use app::testing::{TempDir, sample_issue};

fn user_template(body: &str, include_safety_check: bool) -> PromptTemplate {
    PromptTemplate {
        id: "custom-1".to_string(),
        name: "Sentry link".to_string(),
        body: body.to_string(),
        include_safety_check,
        builtin: false,
    }
}

fn template_ids(templates: &Templates) -> Vec<String> {
    templates.templates.iter().map(|template| template.id.clone()).collect()
}

#[test]
fn every_placeholder_is_filled_from_the_issue() {
    let issue = sample_issue("1");
    let body = "{link}|{short_id}|{title}|{project}|{repo}|{culprit}|{level}|{events}|{users}|{first_seen}|{last_seen}|\
                {issue_id}|{priority}|{assignee}|{sentry_status}";

    let prompt = render(
        &user_template(body, false),
        &issue,
        Some(Path::new("/path/to/repo")),
        None,
    );

    assert_eq!(
        prompt,
        "https://acme.sentry.example/issues/1/|WEB-1|TypeError: example 1|web-backend|/path/to/repo|\
         app/handlers/example|error|3|1|2026-01-01T00:00:00Z|2026-01-02T00:00:00Z|1|medium|Ada Example|unresolved"
    );
}

#[test]
fn missing_values_become_empty() {
    let issue = Issue {
        id: "9".to_string(),
        short_id: "WEB-9".to_string(),
        permalink: "https://acme.sentry.example/issues/9/".to_string(),
        ..Issue::default()
    };
    let body = "[{repo}][{culprit}][{level}][{events}][{users}][{first_seen}][{last_seen}][{title}]\
                [{priority}][{assignee}][{sentry_status}] {link}";

    let prompt = render(&user_template(body, false), &issue, None, None);

    assert_eq!(prompt, "[][][][][][][][][][][] https://acme.sentry.example/issues/9/");
}

#[test]
fn unknown_placeholders_stay_as_written_and_are_listed_once() {
    let issue = sample_issue("1");
    let body = "{link} {ticket} {Link} {ticket} {} {\"key\": 1} {not closed";

    let prompt = render(&user_template(body, false), &issue, None, None);

    assert_eq!(
        prompt,
        "https://acme.sentry.example/issues/1/ {ticket} {Link} {ticket} {} {\"key\": 1} {not closed"
    );
    assert_eq!(
        unknown_placeholders(body),
        vec!["ticket".to_string(), "Link".to_string()]
    );
    assert_eq!(
        placeholder_warning(body),
        "Not a placeholder, sent as written: {ticket}, {Link}"
    );
    assert_eq!(placeholder_warning("{link} {note} {safety} {details}"), "");
    let every_placeholder = placeholders()
        .iter()
        .map(|placeholder| format!("{{{}}}", placeholder.name))
        .collect::<Vec<String>>()
        .join(" ");
    assert!(unknown_placeholders(&every_placeholder).is_empty());
}

#[test]
fn a_value_holding_braces_is_not_filled_again() {
    let issue = Issue {
        title: "Missing {link} in {template}".to_string(),
        permalink: "https://acme.sentry.example/issues/1/".to_string(),
        ..Issue::default()
    };

    let prompt = render(&user_template("{title}", false), &issue, None, None);

    assert_eq!(prompt, "Missing {link} in {template}");
}

#[test]
fn safety_check_goes_first_when_the_body_has_no_safety_placeholder() {
    let issue = sample_issue("1");

    let prompt = render(
        &user_template("{link}\n\nFind the root cause.", true),
        &issue,
        None,
        None,
    );

    assert_eq!(
        prompt,
        format!(
            "{}\n\nhttps://acme.sentry.example/issues/1/\n\nFind the root cause.",
            safety_rules()
        )
    );
}

#[test]
fn safety_check_goes_where_the_body_puts_it() {
    let issue = sample_issue("1");

    let prompt = render(&user_template("{link}\n\n{safety}\n\nGo.", true), &issue, None, None);

    assert_eq!(
        prompt,
        format!("https://acme.sentry.example/issues/1/\n\n{}\n\nGo.", safety_rules())
    );
}

#[test]
fn safety_check_off_leaves_it_out_with_its_blank_line() {
    let issue = sample_issue("1");

    let without_placeholder = render(&user_template("{link}\n\nGo.", false), &issue, None, None);
    let with_placeholder_paragraph = render(&user_template("{link}\n\n{safety}\n\nGo.", false), &issue, None, None);
    let with_placeholder_first = render(&user_template("{safety}\n\n{link}", false), &issue, None, None);
    let with_placeholder_inline = render(&user_template("Rules: {safety}.", false), &issue, None, None);

    assert_eq!(without_placeholder, "https://acme.sentry.example/issues/1/\n\nGo.");
    assert_eq!(
        with_placeholder_paragraph,
        "https://acme.sentry.example/issues/1/\n\nGo."
    );
    assert_eq!(with_placeholder_first, "https://acme.sentry.example/issues/1/");
    assert_eq!(with_placeholder_inline, "Rules: .");
    for prompt in [without_placeholder, with_placeholder_paragraph, with_placeholder_first] {
        assert!(!prompt.contains("Safety:"));
    }
}

#[test]
fn note_goes_where_the_body_has_it_or_at_the_end() {
    let issue = sample_issue("1");
    let with_note_placeholder = user_template("{link}\n\nAlso: {note}\n\nThanks.", false);
    let without_note_placeholder = user_template("{link}", false);

    assert_eq!(
        render(&with_note_placeholder, &issue, None, Some(" Look at retries. ")),
        "https://acme.sentry.example/issues/1/\n\nAlso: Look at retries.\n\nThanks."
    );
    assert_eq!(
        render(&with_note_placeholder, &issue, None, None),
        "https://acme.sentry.example/issues/1/\n\nAlso: \n\nThanks."
    );
    assert_eq!(
        render(&without_note_placeholder, &issue, None, Some("Look at retries.")),
        "https://acme.sentry.example/issues/1/\n\nNote from me:\nLook at retries."
    );
    assert_eq!(
        render_for_editing(&with_note_placeholder, &issue, None, None),
        "https://acme.sentry.example/issues/1/\n\nAlso: {note}\n\nThanks."
    );
}

#[test]
fn details_is_the_issue_header_without_empty_lines() {
    let sparse_issue = Issue {
        short_id: "WEB-9".to_string(),
        title: "Timeout".to_string(),
        project: "web-backend".to_string(),
        permalink: "https://acme.sentry.example/issues/9/".to_string(),
        ..Issue::default()
    };

    let prompt = render(&user_template("{details}", false), &sparse_issue, None, None);

    assert_eq!(
        prompt,
        "Sentry issue WEB-9: Timeout\nProject: web-backend\nPermalink: https://acme.sentry.example/issues/9/"
    );
}

#[test]
fn built_in_templates_are_the_launch_actions_with_their_labels_and_the_safety_check() {
    let templates = Templates::default();

    assert_eq!(template_ids(&templates), ["verify", "reproduce", "plan", "fix", "open"]);
    for (template, action) in templates
        .templates
        .iter()
        .zip(Action::all().into_iter().filter(|action| action.is_launch()))
    {
        assert_eq!(template.name, action.label());
        assert_eq!(Some(template.id.as_str()), action.template_id());
        assert!(template.builtin);
        assert!(template.include_safety_check);
        assert!(template.body.contains(action_instructions(action).unwrap()));
    }
    assert_eq!(PromptTemplate::builtin(Action::Later), None);
    assert_eq!(PromptTemplate::builtin(Action::Ignore), None);
}

#[test]
fn missing_file_gives_the_built_ins_and_a_saved_list_loads_the_same() {
    let temp = TempDir::new("templates-round-trip");
    let config_dir = temp.path().join("config");

    let mut templates = Templates::load(&config_dir).unwrap();
    assert_eq!(templates, Templates::default());

    let new_template_id = templates.add("Sentry link");
    templates
        .update(&new_template_id, "Sentry link", "{link}\n\nCheck it.", false)
        .unwrap();
    templates
        .update("fix", "Fix it", "{link}\n\nFix it my way.", true)
        .unwrap();
    templates.save(&config_dir).unwrap();

    let loaded = Templates::load(&config_dir).unwrap();
    assert_eq!(loaded, templates);
    assert_eq!(loaded.find("custom-1").unwrap().body, "{link}\n\nCheck it.");
    assert!(!loaded.find("custom-1").unwrap().include_safety_check);
    assert_eq!(loaded.find("fix").unwrap().body, "{link}\n\nFix it my way.");
}

#[test]
fn invalid_file_is_an_error_and_is_left_alone() {
    let temp = TempDir::new("templates-invalid");
    let config_dir = temp.path().join("config");
    fs::create_dir_all(&config_dir).unwrap();
    fs::write(config_dir.join("templates.json"), "{ not json").unwrap();

    let result = Templates::load(&config_dir);

    assert!(matches!(result, Err(AppError::CorruptFile { .. })), "{result:?}");
    assert_eq!(
        fs::read_to_string(config_dir.join("templates.json")).unwrap(),
        "{ not json"
    );
}

#[test]
fn loading_puts_built_ins_first_restores_missing_ones_and_drops_repeated_ids() {
    let temp = TempDir::new("templates-normalize");
    let config_dir = temp.path().join("config");
    fs::create_dir_all(&config_dir).unwrap();
    fs::write(
        config_dir.join("templates.json"),
        r#"{"templates": [
            {"id": "custom-2", "name": "Mine", "body": "{link}"},
            {"id": "fix", "name": "My fix", "body": "{link} fix", "include_safety_check": true},
            {"id": "custom-2", "name": "Copy", "body": "{link}"},
            {"id": "", "name": "No id", "body": "{link}"},
            {"id": "custom-1", "name": "Older", "body": "{link}", "builtin": true}
        ]}"#,
    )
    .unwrap();

    let templates = Templates::load(&config_dir).unwrap();

    assert_eq!(
        template_ids(&templates),
        ["verify", "reproduce", "plan", "fix", "open", "custom-2", "custom-1"]
    );
    assert_eq!(templates.find("fix").unwrap().name, "My fix");
    assert!(templates.find("fix").unwrap().builtin);
    assert_eq!(
        templates.find("verify").unwrap(),
        &PromptTemplate::builtin(Action::VerifyReal).unwrap()
    );
    assert_eq!(templates.find("custom-2").unwrap().name, "Mine");
    assert!(templates.find("custom-2").unwrap().include_safety_check);
    assert!(!templates.find("custom-1").unwrap().builtin);
}

#[test]
fn reset_puts_a_built_in_back_to_its_default() {
    let mut templates = Templates::default();
    templates.update("plan", "My plan", "{link}", false).unwrap();

    templates.reset("plan").unwrap();

    assert_eq!(templates, Templates::default());
}

#[test]
fn user_templates_cannot_be_reset_and_built_ins_cannot_be_deleted() {
    let mut templates = Templates::default();
    let new_template_id = templates.add("Mine");

    assert!(matches!(
        templates.reset(&new_template_id),
        Err(AppError::InvalidSetting { .. })
    ));
    assert!(matches!(templates.delete("fix"), Err(AppError::InvalidSetting { .. })));
    assert_eq!(
        templates.delete("custom-9"),
        Err(AppError::UnknownTemplate {
            template_id: "custom-9".to_string()
        })
    );
    assert_eq!(templates.templates.len(), 6);
}

#[test]
fn user_templates_are_added_at_the_end_renamed_and_deleted() {
    let mut templates = Templates::default();

    let first_id = templates.add("New template");
    let second_id = templates.add("New template");
    templates.update(&first_id, "  Link only  ", "{link}", true).unwrap();
    templates.delete(&first_id).unwrap();
    let third_id = templates.add("New template");

    assert_eq!(first_id, "custom-1");
    assert_eq!(second_id, "custom-2");
    assert_eq!(third_id, "custom-3");
    assert_eq!(
        template_ids(&templates),
        ["verify", "reproduce", "plan", "fix", "open", "custom-2", "custom-3"]
    );
    let added = templates.find("custom-2").unwrap();
    assert!(!added.builtin);
    assert!(added.include_safety_check);
    assert!(added.body.contains("{link}"));
}

#[test]
fn a_blank_name_or_text_is_not_saved() {
    let mut templates = Templates::default();

    assert!(matches!(
        templates.update("fix", " ", "{link}", true),
        Err(AppError::InvalidSetting { .. })
    ));
    assert!(matches!(
        templates.update("fix", "Fix it", " \n", true),
        Err(AppError::InvalidSetting { .. })
    ));
    assert_eq!(
        templates.update("custom-9", "Name", "{link}", true),
        Err(AppError::UnknownTemplate {
            template_id: "custom-9".to_string()
        })
    );
    assert_eq!(templates, Templates::default());
}

#[test]
fn the_preview_uses_a_sample_issue_and_a_sample_repo_folder() {
    let preview = preview_template("{link} {short_id} {repo} {note}", false);

    assert_eq!(
        preview,
        format!(
            "{} {} /path/to/web-backend {{note}}",
            preview_issue().permalink,
            preview_issue().short_id
        )
    );
    assert!(preview_template("{link}", true).starts_with("Safety:\n"));
}

#[test]
fn rendered_prompts_use_no_em_dash() {
    for template in Templates::default().templates {
        let prompt = render(&template, &preview_issue(), Some(preview_repo_path()), Some("note"));
        assert!(!prompt.contains('\u{2014}'), "{}", template.id);
    }
}

#[test]
fn every_placeholder_render_knows_has_a_row_with_its_sample_value() {
    let rows = variable_rows();
    let names: Vec<&str> = placeholders().iter().map(|placeholder| placeholder.name).collect();

    assert_eq!(rows.len(), names.len());
    for (row, name) in rows.iter().zip(&names) {
        assert_eq!(row.placeholder, format!("{{{name}}}"));
        assert!(!row.meaning.is_empty(), "{name}");
        assert!(!row.sample_value.is_empty(), "{name}");
        assert!(!row.sample_value.contains('\n'), "{name}");
        let template = PromptTemplate {
            body: format!("{{{name}}}"),
            include_safety_check: true,
            ..PromptTemplate::default()
        };
        let for_editing = render_for_editing(
            &template,
            &preview_issue(),
            Some(preview_repo_path()),
            Some(&preview_event()),
        );
        let rendered = append_note(&for_editing, (*name == "note").then(preview_note));
        assert!(
            !rendered.contains(&format!("{{{name}}}")),
            "render leaves {{{name}}} as written"
        );
        assert!(rendered.ends_with(&preview_value(name).unwrap()), "{name}");
    }
    assert_eq!(preview_value("ticket"), None);
    assert!(unknown_placeholders("{ticket}").contains(&"ticket".to_string()));
}

#[test]
fn the_sample_issue_is_generic_and_fully_filled() {
    let issue = preview_issue();

    assert_eq!(issue.project, "web-backend");
    assert!(issue.permalink.starts_with("https://acme.sentry.io/"));
    for value in [&issue.culprit, &issue.level, &issue.first_seen, &issue.last_seen] {
        assert!(value.as_deref().is_some_and(|text| !text.is_empty()));
    }
    assert!(issue.count.is_some() && issue.user_count.is_some());
    let events_row = variable_rows()
        .into_iter()
        .find(|row| row.placeholder == "{events}")
        .unwrap();
    assert_eq!(events_row.sample_value, "1284");
}

#[test]
fn the_variables_are_grouped_and_the_two_ids_are_told_apart() {
    let rows = variable_rows();
    assert_eq!(rows.len(), 28);
    let event_start = rows
        .iter()
        .position(|row| row.group == PlaceholderGroup::LatestEvent)
        .unwrap();
    assert_eq!(rows[event_start].placeholder, "{stacktrace}");
    assert!(
        rows[event_start..]
            .iter()
            .all(|row| row.group == PlaceholderGroup::LatestEvent)
    );
    assert_eq!(
        (rows[1].placeholder.as_str(), rows[2].placeholder.as_str()),
        ("{short_id}", "{issue_id}")
    );
    assert_eq!(rows[1].sample_value, "WEB-BACKEND-3K");
    assert_eq!(rows[2].sample_value, "4512987301");
    assert_ne!(rows[1].meaning, rows[2].meaning);
    assert!(rows[event_start].sample_value.starts_with("TypeError: Cannot read"));
}
