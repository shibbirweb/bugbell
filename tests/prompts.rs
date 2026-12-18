use std::path::Path;

use app::actions::build_prompt::{action_instructions, append_note, build_prompt, safety_rules};
use app::models::issue::Issue;
use app::support::action::Action;
use app::testing::sample_issue;

fn launch_actions() -> Vec<Action> {
    Action::all().into_iter().filter(|action| action.is_launch()).collect()
}

#[test]
fn every_launch_action_starts_with_the_issue_header() {
    let issue = sample_issue("1");

    for action in launch_actions() {
        let prompt = build_prompt(action, &issue, Some(Path::new("/path/to/repo")), None).expect("prompt");

        assert!(
            prompt.starts_with("Sentry issue WEB-1: TypeError: example 1\n"),
            "{action:?}"
        );
        for expected_line in [
            "Project: web-backend",
            "Culprit: app/handlers/example",
            "Level: error",
            "Events: 3",
            "Users affected: 1",
            "First seen: 2026-01-01T00:00:00Z",
            "Last seen: 2026-01-02T00:00:00Z",
            "Permalink: https://acme.sentry.example/issues/1/",
            "Repository: /path/to/repo",
        ] {
            assert!(prompt.contains(expected_line), "{action:?} misses {expected_line}");
        }
    }
}

#[test]
fn every_launch_action_asks_to_read_the_issue_first_and_carries_the_safety_rules() {
    let issue = sample_issue("1");

    for action in launch_actions() {
        let prompt = build_prompt(action, &issue, Some(Path::new("/path/to/repo")), None).expect("prompt");

        assert!(
            prompt.contains("Read the issue with the Sentry tools (start from the permalink) before anything else.")
        );
        assert!(prompt.contains(safety_rules()));
        assert!(safety_rules().contains("run `git status` and check the current branch"));
        assert!(safety_rules().contains("stop and ask me what to do"));
        assert!(safety_rules().contains("CLAUDE.md or AGENTS.md"));
        assert!(safety_rules().contains("Do not commit or push unless I say so."));
        let read_first = prompt.find("Read the issue with the Sentry tools").unwrap();
        let safety = prompt.find("Safety:").unwrap();
        let task = prompt.find("Task (").unwrap();
        assert!(
            read_first < safety && safety < task,
            "{action:?} has its blocks out of order"
        );
    }
}

#[test]
fn each_launch_action_has_its_own_task_and_no_other_actions_task() {
    let issue = sample_issue("1");

    for action in launch_actions() {
        let prompt = build_prompt(action, &issue, None, None).expect("prompt");
        let own_task = action_instructions(action).expect("task");

        assert!(prompt.contains(&format!("Task ({}):\n{own_task}", action.label())));
        for other_action in launch_actions() {
            if other_action == action {
                continue;
            }
            let other_task = action_instructions(other_action).expect("task");
            assert!(
                !prompt.contains(other_task),
                "{action:?} leaks the task of {other_action:?}"
            );
            assert!(
                !prompt.contains(other_action.label()),
                "{action:?} names {other_action:?}"
            );
        }
    }
}

#[test]
fn task_texts_say_what_each_action_may_and_may_not_do() {
    let verify = action_instructions(Action::VerifyReal).unwrap();
    assert!(verify.contains("real bug, noise, a bot, or already fixed"));
    assert!(verify.contains("Make no code changes"));
    assert!(verify.contains("verdict"));

    let reproduce = action_instructions(Action::ReproduceLocally).unwrap();
    assert!(reproduce.contains("reproduce it in the local environment"));
    assert!(reproduce.contains("Do not fix it yet"));

    let plan = action_instructions(Action::InvestigatePlan).unwrap();
    assert!(plan.contains("root cause"));
    assert!(plan.contains("Do not edit any code"));

    let fix = action_instructions(Action::Fix).unwrap();
    assert!(fix.contains("smallest fix on a new branch"));
    assert!(fix.contains("Stop before committing"));

    let open_session = action_instructions(Action::OpenSession).unwrap();
    assert!(open_session.contains("wait for my instructions"));
}

#[test]
fn later_and_ignore_build_no_prompt() {
    let issue = sample_issue("1");

    assert_eq!(build_prompt(Action::Later, &issue, None, Some("note")), None);
    assert_eq!(build_prompt(Action::Ignore, &issue, None, Some("note")), None);
    assert_eq!(action_instructions(Action::Later), None);
    assert_eq!(action_instructions(Action::Ignore), None);
}

#[test]
fn note_is_appended_at_the_end_under_its_heading() {
    let issue = sample_issue("1");

    let prompt = build_prompt(Action::Fix, &issue, None, Some("  Only touch the API layer.\n")).expect("prompt");

    assert!(prompt.ends_with("\n\nNote from me:\nOnly touch the API layer."));
}

#[test]
fn blank_or_missing_note_adds_nothing() {
    let issue = sample_issue("1");

    let without_note = build_prompt(Action::Fix, &issue, None, None).expect("prompt");
    let blank_note = build_prompt(Action::Fix, &issue, None, Some("   ")).expect("prompt");

    assert_eq!(without_note, blank_note);
    assert!(!without_note.contains("Note from me:"));
}

#[test]
fn append_note_works_on_an_edited_prompt() {
    assert_eq!(
        append_note("My own prompt.\n\n", Some("Be brief.")),
        "My own prompt.\n\nNote from me:\nBe brief."
    );
    assert_eq!(append_note("My own prompt.", None), "My own prompt.");
}

#[test]
fn missing_issue_fields_and_repo_are_left_out_instead_of_printed_empty() {
    let issue = Issue {
        id: "9".to_string(),
        short_id: "WEB-9".to_string(),
        title: "Timeout".to_string(),
        project: "web-backend".to_string(),
        permalink: "https://acme.sentry.example/issues/9/".to_string(),
        culprit: Some("  ".to_string()),
        ..Issue::default()
    };

    let prompt = build_prompt(Action::OpenSession, &issue, None, None).expect("prompt");

    for missing_label in [
        "Culprit:",
        "Level:",
        "Events:",
        "Users affected:",
        "First seen:",
        "Last seen:",
        "Repository:",
    ] {
        assert!(!prompt.contains(missing_label), "prompt shows an empty {missing_label}");
    }
    assert!(prompt.contains("Permalink: https://acme.sentry.example/issues/9/"));
}

#[test]
fn prompts_use_no_em_dash() {
    let issue = sample_issue("1");

    for action in launch_actions() {
        let prompt = build_prompt(action, &issue, Some(Path::new("/path/to/repo")), Some("note")).expect("prompt");
        assert!(!prompt.contains('\u{2014}'), "{action:?}");
    }
}

/// The prompt as `build_prompt` wrote it before prompt templates: header, read-first line, safety, task.
fn prompt_before_templates(action: Action, header: &str) -> String {
    format!(
        "{header}\n\nRead the issue with the Sentry tools (start from the permalink) before anything else.\n\n{}\n\n\
         Task ({}):\n{}",
        safety_rules(),
        action.label(),
        action_instructions(action).unwrap(),
    )
}

#[test]
fn built_in_templates_give_exactly_the_prompts_from_before_templates() {
    let full_issue = sample_issue("1");
    let full_header = "Sentry issue WEB-1: TypeError: example 1\nProject: web-backend\nCulprit: app/handlers/example\n\
                       Level: error\nEvents: 3\nUsers affected: 1\nFirst seen: 2026-01-01T00:00:00Z\n\
                       Last seen: 2026-01-02T00:00:00Z\nPermalink: https://acme.sentry.example/issues/1/\n\
                       Repository: /path/to/repo";
    let sparse_issue = Issue {
        id: "9".to_string(),
        short_id: "WEB-9".to_string(),
        title: "Timeout".to_string(),
        project: "web-backend".to_string(),
        permalink: "https://acme.sentry.example/issues/9/".to_string(),
        ..Issue::default()
    };
    let sparse_header =
        "Sentry issue WEB-9: Timeout\nProject: web-backend\nPermalink: https://acme.sentry.example/issues/9/";

    for action in launch_actions() {
        assert_eq!(
            build_prompt(action, &full_issue, Some(Path::new("/path/to/repo")), None).unwrap(),
            prompt_before_templates(action, full_header),
            "{action:?}"
        );
        assert_eq!(
            build_prompt(action, &sparse_issue, None, Some("Be brief.")).unwrap(),
            format!(
                "{}\n\nNote from me:\nBe brief.",
                prompt_before_templates(action, sparse_header)
            ),
            "{action:?}"
        );
    }
}
