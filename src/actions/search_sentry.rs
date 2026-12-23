//! Writes the search terms of a Sentry query. A value can only ever be a value: it never ends its term, starts another
//! one or acts as a wildcard.

/// `key:"value"`, or `key:["one", "two"]` for several values, which match when one of them does. `None` without a value.
pub fn term(search_key: &str, values: &[String]) -> Option<String> {
    match values {
        [] => None,
        [value] => Some(format!("{search_key}:{}", quoted(value))),
        values => {
            let quoted_values: Vec<String> = values.iter().map(|value| quoted(value)).collect();
            Some(format!("{search_key}:[{}]", quoted_values.join(", ")))
        }
    }
}

/// The value in quotes. Sentry reads `\"` as a quote and `\*` as a star, and any other backslash as itself, so a
/// backslash is not doubled. It has no way to write what `is_searchable` refuses: such a backslash is left out here,
/// because it would take the closing quote away or turn the star into a wildcard.
pub fn quoted(value: &str) -> String {
    let mut escaped = String::new();
    let mut backslash_count = 0;
    for character in value.chars() {
        if character == '*' && backslash_count % 2 == 1 {
            escaped.pop();
        }
        backslash_count = if character == '\\' { backslash_count + 1 } else { 0 };
        if matches!(character, '"' | '*') {
            escaped.push('\\');
        }
        escaped.push(if character.is_control() { ' ' } else { character });
    }
    format!("\"{}\"", escaped.trim_end_matches('\\'))
}

/// Whether Sentry can search for exactly this value.
pub fn is_searchable(value: &str) -> bool {
    let mut backslash_count = 0;
    for character in value.chars() {
        if character.is_control() || (character == '*' && backslash_count % 2 == 1) {
            return false;
        }
        backslash_count = if character == '\\' { backslash_count + 1 } else { 0 };
    }
    !value.trim().is_empty() && backslash_count == 0
}

/// The search key of a tag. `None` for a name that Sentry does not allow for tags.
pub fn tag_key(tag_name: &str) -> Option<String> {
    let is_allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b':' | b'-');
    if tag_name.is_empty() || !tag_name.bytes().all(is_allowed) {
        return None;
    }
    Some(format!("tags[{tag_name}]"))
}

/// The short id in `text`, when all of it is one: a project's name in capitals, a dash, then letters and digits.
pub fn short_id_in(text: &str, projects: &[String]) -> Option<String> {
    let short_id = text.trim().to_uppercase();
    let is_short_id = projects.iter().any(|project| {
        short_id
            .strip_prefix(&project.to_uppercase())
            .and_then(|rest| rest.strip_prefix('-'))
            .is_some_and(|code| !code.is_empty() && code.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    });
    is_short_id.then_some(short_id)
}
