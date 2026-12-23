use app::actions::search_sentry::{is_searchable, quoted, short_id_in, tag_key, term};

/// Reads a search the way Sentry does: `key:value` or `key:[value, value]`, where a quoted value goes on until the first
/// quote without a backslash right before it. `None` when a quote is left open.
fn read_terms(search: &str) -> Option<Vec<(String, Vec<String>)>> {
    let mut terms = Vec::new();
    let mut rest = search.trim_start();
    while !rest.is_empty() {
        let (key, after_key) = match rest.find([':', '"']) {
            Some(position) if rest[position..].starts_with(':') => (&rest[..position], &rest[position + 1..]),
            _ => ("", rest),
        };
        let mut values = Vec::new();
        if let Some(mut list) = after_key.strip_prefix('[') {
            loop {
                let (value, after_value) = read_quoted(list)?;
                values.push(value);
                match after_value.strip_prefix(", ") {
                    Some(next_value) => list = next_value,
                    None => {
                        rest = after_value.strip_prefix(']')?;
                        break;
                    }
                }
            }
        } else {
            let (value, after_value) = read_quoted(after_key)?;
            values.push(value);
            rest = after_value;
        }
        terms.push((key.to_string(), values));
        rest = rest.trim_start();
    }
    Some(terms)
}

fn read_quoted(text: &str) -> Option<(String, &str)> {
    let content = text.strip_prefix('"')?;
    let mut escaped = String::new();
    let mut characters = content.char_indices().peekable();
    while let Some((position, character)) = characters.next() {
        match character {
            '"' => return Some((escaped, &content[position + 1..])),
            '\\' if characters.peek().is_some_and(|(_, next)| *next == '"') => {
                characters.next();
                escaped.push('"');
            }
            _ => escaped.push(character),
        }
    }
    None
}

/// What Sentry searches for. `None` when a star is a wildcard: one with an even number of backslashes before it.
fn literal(escaped: &str) -> Option<String> {
    let mut text = String::new();
    let mut backslash_count = 0;
    for character in escaped.chars() {
        if character == '*' {
            if backslash_count % 2 == 0 {
                return None;
            }
            text.pop();
        }
        backslash_count = if character == '\\' { backslash_count + 1 } else { 0 };
        text.push(character);
    }
    Some(text)
}

const HOSTILE_VALUES: [&str; 15] = [
    r#"a" is:resolved"#,
    r#"" assigned:"robin.vale@example.com"#,
    r#"\" is:resolved ""#,
    r#"a\\" b"#,
    "x] level:fatal [y",
    "one, two",
    "!is:unresolved",
    "level:fatal",
    "*",
    "**a*",
    r#""*"#,
    "OR",
    "(a) AND (b)",
    r"App\Exceptions\OrderError",
    ">=5",
];

#[test]
fn a_hostile_value_stays_one_value_and_is_searched_as_it_is() {
    for value in HOSTILE_VALUES {
        assert!(is_searchable(value), "{value}");
        let search = format!("{} {}", term("release", &[value.to_string()]).unwrap(), quoted("last"));

        let terms = read_terms(&search).unwrap_or_else(|| panic!("an open quote in {search}"));

        assert_eq!(terms.len(), 2, "{search}");
        assert_eq!(terms[0].0, "release");
        assert_eq!(terms[0].1.len(), 1, "{search}");
        assert_eq!(literal(&terms[0].1[0]).as_deref(), Some(value), "{search}");
        assert_eq!(terms[1], (String::new(), vec!["last".to_string()]));
    }
}

#[test]
fn hostile_values_in_a_list_stay_apart() {
    let values = HOSTILE_VALUES.map(str::to_string);

    let terms = read_terms(&term("tags[server]", &values).unwrap()).unwrap();

    assert_eq!(terms.len(), 1);
    assert_eq!(terms[0].0, "tags[server]");
    let literals: Vec<String> = terms[0].1.iter().map(|escaped| literal(escaped).unwrap()).collect();
    assert_eq!(literals, values);
}

#[test]
fn what_sentry_cannot_write_is_refused_and_still_harmless() {
    for value in [r"C:\logs\", r"\", r"a\\", r"C:\*", r"a\\\*b", "two\nlines", " ", ""] {
        assert!(!is_searchable(value), "{value:?}");
        let search = format!("{} {}", term("release", &[value.to_string()]).unwrap(), quoted("last"));

        let terms = read_terms(&search).unwrap_or_else(|| panic!("an open quote in {search}"));

        assert_eq!(terms.len(), 2, "{search}");
        assert!(literal(&terms[0].1[0]).is_some(), "a wildcard in {search}");
    }
}

#[test]
fn terms_are_written_as_sentry_documents_them() {
    let values = |values: &[&str]| values.iter().map(|value| value.to_string()).collect::<Vec<_>>();

    assert_eq!(term("release", &[]), None);
    assert_eq!(
        term("release", &values(&["12.0"])).as_deref(),
        Some(r#"release:"12.0""#)
    );
    assert_eq!(
        term("release", &values(&["12.0", "13.0"])).as_deref(),
        Some(r#"release:["12.0", "13.0"]"#)
    );
}

#[test]
fn a_tag_name_can_only_be_a_name() {
    assert_eq!(tag_key("server.name").as_deref(), Some("tags[server.name]"));
    for name in ["", "a b", "a]:x is:resolved tags[b", "a,number", "caf\u{e9}", "\"a\""] {
        assert_eq!(tag_key(name), None, "{name}");
    }
}

#[test]
fn a_short_id_is_a_known_project_with_a_code() {
    let projects = ["web-backend".to_string(), "worker".to_string()];

    assert_eq!(
        short_id_in(" web-backend-3k ", &projects).as_deref(),
        Some("WEB-BACKEND-3K")
    );
    assert_eq!(short_id_in("WORKER-1C", &projects).as_deref(), Some("WORKER-1C"));
    for text in ["UTF-8", "worker", "worker-", "worker-1c is:resolved", "WEB-1A"] {
        assert_eq!(short_id_in(text, &projects), None, "{text}");
    }
}
