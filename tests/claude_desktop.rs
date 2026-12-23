use std::path::Path;

use app::actions::build_prompt::{append_note, build_prompt, render_for_editing, safety_rules};
use app::config::templates::PromptTemplate;
use app::models::event::{Breadcrumb, Event, EventException, EventTag, StackFrame};
use app::services::claude_desktop::{
    ClaudeDesktop, DesktopLauncher, DesktopOs, desktop_link, desktop_open_command, shorten_prompt, windows_desktop_link,
};
use app::support::action::Action;
use app::support::errors::AppError;
use app::testing::{TempDir, sample_issue};

/// Reverses the percent-encoding of one link value, so a test can read back what Claude Desktop will see.
fn url_decode(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        if bytes[position] == b'%' {
            let hex = std::str::from_utf8(&bytes[position + 1..position + 3]).unwrap();
            decoded.push(u8::from_str_radix(hex, 16).unwrap());
            position += 3;
        } else {
            decoded.push(bytes[position]);
            position += 1;
        }
    }
    String::from_utf8(decoded).unwrap()
}

fn link_values(link: &str) -> (String, String) {
    let query = link.strip_prefix("claude://code/new?").unwrap();
    let (prompt_part, folder_part) = query.split_once('&').unwrap();
    (
        url_decode(prompt_part.strip_prefix("q=").unwrap()),
        url_decode(folder_part.strip_prefix("folder=").unwrap()),
    )
}

#[test]
fn the_link_starts_a_claude_code_session_with_q_and_folder() {
    let link = desktop_link("Fix the failing test", Path::new("/path/to/repo"));

    assert_eq!(
        link,
        "claude://code/new?q=Fix%20the%20failing%20test&folder=%2Fpath%2Fto%2Frepo"
    );
}

#[test]
fn spaces_quotes_ampersands_hashes_newlines_and_non_ascii_are_encoded() {
    let prompt = "a b \"c\" 'd' & e=f #g ?h\nnext line\tcafé 漢 100% +";

    let link = desktop_link(prompt, Path::new("/path/to/my repo & #1"));

    assert_eq!(
        link,
        "claude://code/new?q=a%20b%20%22c%22%20%27d%27%20%26%20e%3Df%20%23g%20%3Fh%0Anext%20line%09caf%C3%A9%20%E6%BC%A2\
         %20100%25%20%2B&folder=%2Fpath%2Fto%2Fmy%20repo%20%26%20%231"
    );
    assert_eq!(link.matches('&').count(), 1);
    assert!(!link.contains('#'));
    assert!(!link.contains(' '));
    assert_eq!(
        link_values(&link),
        (prompt.to_string(), "/path/to/my repo & #1".to_string())
    );
}

#[test]
fn unreserved_characters_stay_as_they_are() {
    let link = desktop_link("AZaz09-._~", Path::new("/r"));

    assert_eq!(link, "claude://code/new?q=AZaz09-._~&folder=%2Fr");
}

#[test]
fn a_prompt_up_to_13000_characters_is_kept_whole() {
    let prompt = "é".repeat(13_000);

    let (sent_prompt, _) = link_values(&desktop_link(&prompt, Path::new("/r")));

    assert_eq!(sent_prompt, prompt);
}

#[test]
fn a_long_prompt_keeps_the_safety_block_the_task_and_the_note() {
    let mut issue = sample_issue("7");
    issue.title = format!("TypeError: {}", "x".repeat(20_000));
    let prompt = build_prompt(Action::Fix, &issue, Some(Path::new("/r")), Some("Be brief.")).unwrap();
    let safety_start = prompt.find(safety_rules()).unwrap();
    let kept_part = &prompt[safety_start..];

    let (sent_prompt, _) = link_values(&desktop_link(&prompt, Path::new("/r")));

    assert!(prompt.chars().count() > 13_000);
    assert!(sent_prompt.chars().count() <= 13_000);
    assert!(sent_prompt.starts_with("Sentry issue WEB-7: TypeError: xxx"));
    assert!(sent_prompt.ends_with(kept_part));
    assert!(sent_prompt.ends_with("Note from me:\nBe brief."));
    assert!(
        sent_prompt
            .contains("[Issue details shortened to fit the Claude Desktop link. Read the full issue in Sentry.]")
    );
}

#[test]
fn shortening_counts_characters_not_bytes() {
    let prompt = format!("{}\n\n{}\n\nTask:\nfix", "é".repeat(200), safety_rules());

    let shortened = shorten_prompt(&prompt, 500);

    assert_eq!(shortened.chars().count(), 500);
    assert!(shortened.starts_with("éé"));
    assert!(shortened.ends_with("Task:\nfix"));
}

#[test]
fn a_long_prompt_without_the_safety_block_is_cut_at_the_end() {
    let prompt = format!("{}{}", "a".repeat(50), "b".repeat(50));

    assert_eq!(
        shorten_prompt(&prompt, 60),
        format!("{}{}", "a".repeat(50), "b".repeat(10))
    );
}

#[test]
fn a_safety_block_and_task_longer_than_the_limit_keep_their_start() {
    let prompt = format!("Header\n\n{}\n\nTask:\n{}", safety_rules(), "y".repeat(500));

    let shortened = shorten_prompt(&prompt, 100);

    assert_eq!(shortened.chars().count(), 100);
    assert!(shortened.starts_with("Safety:\n"));
}

#[test]
fn the_link_goes_to_the_system_opener_of_each_os() {
    let link = "claude://code/new?q=hi&folder=%2Fr";

    let mac = desktop_open_command(DesktopOs::MacOs, link);
    let windows = desktop_open_command(DesktopOs::Windows, link);
    let linux = desktop_open_command(DesktopOs::Linux, link);

    assert_eq!(mac.program, "open");
    assert_eq!(windows.program, "rundll32");
    assert_eq!(windows.args, ["url.dll,FileProtocolHandler", link]);
    assert_eq!(linux.program, "xdg-open");
    for command_spec in [mac, linux] {
        assert_eq!(command_spec.args, vec![link.to_string()]);
    }
}

#[test]
fn a_link_on_windows_fits_its_command_line_and_keeps_the_task() {
    let issue = sample_issue("1");
    let task = build_prompt(Action::Fix, &issue, Some(Path::new("/r")), Some("Be brief.")).unwrap();
    let prompt = format!("{}\n{task}", "\u{65e5}\u{672c} \"x\" ".repeat(3_000));

    let link = windows_desktop_link(&prompt, Path::new("/r"));

    assert!(desktop_link(&prompt, Path::new("/r")).len() > 32_767);
    assert!(link.len() <= 30_000, "{}", link.len());
    assert!(link_values(&link).0.ends_with("Be brief."));
    let short_prompt = "Fix it";
    assert_eq!(
        windows_desktop_link(short_prompt, Path::new("/r")),
        desktop_link(short_prompt, Path::new("/r"))
    );
}

#[test]
fn a_missing_repo_folder_is_an_error_before_anything_starts() {
    let temp = TempDir::new("claude-desktop-missing");
    let missing_folder = temp.path().join("gone");

    let result = ClaudeDesktop::new(DesktopOs::Linux).open(&missing_folder, "prompt");

    assert_eq!(
        result,
        Err(AppError::RepoFolderMissing {
            repo_path: missing_folder,
        })
    );
}

/// The longest event text a prompt can hold: every block is at its limit.
fn longest_event() -> Event {
    let long_text = |label: &str| Some(format!("{label} {}", "x".repeat(280)));
    let frame = StackFrame {
        function: long_text("function"),
        file: long_text("file"),
        line: Some(5),
        column: Some(1),
        is_in_app: true,
        source_lines: (2..=8).map(|number| (number, "y".repeat(400))).collect(),
    };
    Event {
        exceptions: vec![
            EventException {
                kind: long_text("Error"),
                message: Some("message line\n".repeat(50)),
                frames: vec![frame; 100],
            };
            4
        ],
        tags: vec![
            EventTag {
                key: "area".to_string(),
                value: "z".repeat(280),
            };
            50
        ],
        breadcrumbs: vec![
            Breadcrumb {
                category: long_text("step"),
                ..Breadcrumb::default()
            };
            50
        ],
        ..Event::default()
    }
}

#[test]
fn the_longest_stack_trace_keeps_the_safety_block_the_task_and_the_note() {
    let event_text = "{stacktrace}\n\n{exception}\n\n{breadcrumbs}\n\n{tags}\n\n{stacktrace}";
    for (body, include_safety_check) in [
        (format!("{event_text}\n\n{{safety}}\n\nTask: find the cause."), true),
        (format!("{event_text}\n\nTask: find the cause."), true),
        (format!("{event_text}\n\nTask: find the cause."), false),
    ] {
        let template = PromptTemplate {
            body,
            include_safety_check,
            ..PromptTemplate::default()
        };
        let filled = render_for_editing(&template, &sample_issue("7"), None, Some(&longest_event()));
        let prompt = append_note(&filled, Some("Be brief."));
        assert!(prompt.chars().count() > 13_000);

        let (sent_prompt, _) = link_values(&desktop_link(&prompt, Path::new("/r")));

        assert!(sent_prompt.chars().count() <= 13_000);
        assert_eq!(sent_prompt.contains(safety_rules()), include_safety_check);
        assert!(sent_prompt.ends_with("Task: find the cause.\n\nNote from me:\nBe brief."));
        assert_eq!(sent_prompt.matches("[Sentry data: ").count(), 5);
        assert_eq!(sent_prompt.matches("[End of Sentry data: ").count(), 5);
        assert!(sent_prompt.contains("> (shortened to fit the Claude Desktop link)"));
    }
}
