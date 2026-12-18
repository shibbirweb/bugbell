use std::path::Path;

use crate::actions::build_prompt::{render_for_editing, unknown_placeholders};
use crate::config::templates::PromptTemplate;
use crate::models::issue::Issue;

/// What the Templates window shows for the text being edited: the prompt it gives for a made-up issue, mapped to
/// `/path/to/repo`, with `{note}` left where a note will go.
pub fn preview_template(body: &str, include_safety_check: bool) -> String {
    let template = PromptTemplate {
        body: body.to_string(),
        include_safety_check,
        ..PromptTemplate::default()
    };
    render_for_editing(&template, &preview_issue(), Some(Path::new("/path/to/repo")))
}

/// The warning under the template text when it uses names that are not placeholders; empty when there are none.
pub fn placeholder_warning(body: &str) -> String {
    let unknown_names = unknown_placeholders(body);
    if unknown_names.is_empty() {
        return String::new();
    }
    let name_list = unknown_names
        .iter()
        .map(|name| format!("{{{name}}}"))
        .collect::<Vec<String>>()
        .join(", ");
    format!("Not a placeholder, sent as written: {name_list}")
}

/// A made-up issue for the preview, with every field filled.
pub fn preview_issue() -> Issue {
    Issue {
        id: "1234567890".to_string(),
        short_id: "WEB-1A".to_string(),
        title: "TypeError: Cannot read properties of undefined (reading 'id')".to_string(),
        culprit: Some("app/handlers/orders".to_string()),
        project: "web-backend".to_string(),
        permalink: "https://acme.sentry.io/issues/1234567890/".to_string(),
        level: Some("error".to_string()),
        count: Some(42),
        user_count: Some(7),
        first_seen: Some("2026-01-01T09:00:00Z".to_string()),
        last_seen: Some("2026-01-02T17:30:00Z".to_string()),
    }
}
