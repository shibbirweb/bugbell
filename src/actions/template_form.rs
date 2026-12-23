use crate::actions::build_prompt::{
    PlaceholderGroup, placeholders, preview_event, preview_issue, preview_repo_path, preview_value, render_for_editing,
    unknown_placeholders,
};
use crate::actions::quote_sentry_data::block_content;
use crate::config::templates::PromptTemplate;

/// One row of the Templates window's variables panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableRow {
    pub placeholder: String,
    pub meaning: String,
    pub sample_value: String,
    pub group: PlaceholderGroup,
}

/// What the Templates window shows for the text being edited: the prompt it gives for the sample issue, mapped to
/// the sample repo folder, with `{note}` left where a note will go.
pub fn preview_template(body: &str, include_safety_check: bool) -> String {
    let template = PromptTemplate {
        body: body.to_string(),
        include_safety_check,
        ..PromptTemplate::default()
    };
    render_for_editing(
        &template,
        &preview_issue(),
        Some(preview_repo_path()),
        Some(&preview_event()),
    )
}

/// One row per placeholder: `{name}`, its meaning, and its value for the sample issue on one line (the window cuts
/// long values).
pub fn variable_rows() -> Vec<VariableRow> {
    placeholders()
        .iter()
        .map(|placeholder| VariableRow {
            placeholder: format!("{{{}}}", placeholder.name),
            meaning: placeholder.meaning.to_string(),
            sample_value: block_content(&preview_value(placeholder.name).unwrap_or_default())
                .split_whitespace()
                .collect::<Vec<&str>>()
                .join(" "),
            group: placeholder.group,
        })
        .collect()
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
