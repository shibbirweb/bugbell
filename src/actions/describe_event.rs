use crate::actions::quote_sentry_data::{clean_line, data_block, shorten_lines, without_query_strings};
use crate::models::event::{Event, EventException, EventTag, StackFrame};

/// What an event placeholder becomes. `event` is `None` while it is not loaded or could not be loaded; then, and when
/// the event has no such data, the placeholder says so in a few words. `None` for a name that is not one of these.
pub fn event_value(name: &str, event: Option<&Event>, issue_link: &str) -> Option<String> {
    let what = match name {
        "stacktrace" => "stack trace",
        "exception" | "environment" | "release" | "tags" | "request" | "breadcrumbs" => name,
        "event_time" => "event time",
        "event_link" => "event link",
        "replay_link" => "replay",
        _ => return None,
    };
    let Some(event) = event else {
        return Some(format!("({what} not loaded from Sentry)"));
    };
    let value = match name {
        "stacktrace" => stack_trace(event),
        "exception" => exception_chain(event),
        "environment" => event.tag("environment").map(|environment| short_text(environment, 100)),
        "release" => {
            let release = event.release.as_deref().or_else(|| event.tag("release"));
            release.map(|release| short_text(release, 200))
        }
        "tags" => tag_list(event),
        "request" => request_line(event),
        "breadcrumbs" => breadcrumb_list(event),
        "event_time" => event.created_at.as_deref().map(|event_time| short_text(event_time, 40)),
        "event_link" => event.link(issue_link),
        _ => event.replay_link(issue_link),
    };
    Some(value.unwrap_or_else(|| format!("(no {what} in Sentry)")))
}

/// Every exception of the chain with its frames, the last one first. Each gets an equal share of the room that is
/// left, so a long trace never pushes out the exception that caused it.
fn stack_trace(event: &Event) -> Option<String> {
    if event.exceptions.iter().all(|exception| exception.frames.is_empty()) {
        return None;
    }
    let max_exceptions = 5;
    let shown_count = event.exceptions.len().min(max_exceptions);
    let mut chars_left = 6_000;
    let mut lines = Vec::new();
    for (position, exception) in event.exceptions.iter().rev().take(max_exceptions).enumerate() {
        let mut exception_lines = headline(exception, position > 0);
        for frame in exception.frames.iter().rev() {
            exception_lines.extend(frame_lines(frame));
        }
        let shown_lines = shorten_lines(exception_lines, chars_left / (shown_count - position));
        let used_chars: usize = shown_lines.iter().map(|line| line.chars().count() + 3).sum();
        chars_left = chars_left.saturating_sub(used_chars);
        lines.extend(shown_lines);
    }
    let left_out_count = event.exceptions.len() - shown_count;
    if left_out_count > 0 {
        lines.push(format!("({left_out_count} earlier exceptions left out)"));
    }
    Some(data_block("stack trace", &lines))
}

fn exception_chain(event: &Event) -> Option<String> {
    let mut lines = Vec::new();
    for (position, exception) in event.exceptions.iter().rev().enumerate() {
        lines.extend(headline(exception, position > 0));
    }
    if lines.is_empty() {
        return None;
    }
    Some(data_block("exception", &shorten_lines(lines, 2_000)))
}

/// The type and message of an exception. A long message keeps its first lines.
fn headline(exception: &EventException, is_cause: bool) -> Vec<String> {
    let max_message_lines = 10;
    let text = match (&exception.kind, &exception.message) {
        (Some(kind), Some(message)) => format!("{kind}: {message}"),
        (Some(kind), None) => kind.clone(),
        (None, Some(message)) => message.clone(),
        (None, None) => "Unknown exception".to_string(),
    };
    let label = if is_cause { "Caused by: " } else { "" };
    format!("{label}{text}")
        .lines()
        .take(max_message_lines)
        .map(|line| safe_line(line, 300))
        .collect()
}

/// One line for a library's frame. A frame of the app itself also gets the source around the line that failed.
fn frame_lines(frame: &StackFrame) -> Vec<String> {
    let function = frame.function.as_deref().unwrap_or("(unknown function)");
    let mut place = safe_line(frame.file.as_deref().unwrap_or("unknown file"), 200);
    if let Some(line) = frame.line {
        place.push_str(&format!(":{line}"));
        if let Some(column) = frame.column {
            place.push_str(&format!(":{column}"));
        }
    }
    let library_mark = if frame.is_in_app { "" } else { " [library]" };
    let mut lines = vec![format!("  at {} ({place}){library_mark}", safe_line(function, 200))];
    let Some(failed_line) = frame.line.filter(|_| frame.is_in_app) else {
        return lines;
    };
    let lines_around = 3;
    for (line_number, source) in &frame.source_lines {
        if line_number.abs_diff(failed_line) <= lines_around {
            let mark = if *line_number == failed_line { "->" } else { "  " };
            let source_line = format!("    {mark} {line_number:>5}  {}", clean_line(source, 200));
            lines.push(source_line.trim_end().to_string());
        }
    }
    lines
}

/// One tag per line, without the ones about the person who had the error.
fn tag_list(event: &Event) -> Option<String> {
    let lines: Vec<String> = event
        .tags
        .iter()
        .filter(|tag| !is_personal(tag))
        .map(|tag| format!("{}: {}", safe_line(&tag.key, 100), safe_line(&tag.value, 300)))
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(data_block("tags", &shorten_lines(lines, 2_000)))
}

/// Sentry adds a `user` tag with the id, email or address of the affected user, and apps add their own tags of that kind.
fn is_personal(tag: &EventTag) -> bool {
    let key = tag.key.to_lowercase();
    key.split(|character: char| !character.is_alphanumeric()).any(|word| {
        word == "ip"
            || word.starts_with("ipaddr")
            || [
                "user", "email", "phone", "cookie", "header", "auth", "token", "session", "query",
            ]
            .iter()
            .any(|private_word| word.contains(private_word))
    })
}

fn request_line(event: &Event) -> Option<String> {
    let request = event.request.as_ref()?;
    let method = request.method.as_deref().unwrap_or_default();
    let line = format!("{} {}", safe_line(method, 20), safe_line(&request.url, 500));
    Some(data_block("request", &[line.trim().to_string()]))
}

/// The last steps before the error, newest first, so shortening drops the oldest.
fn breadcrumb_list(event: &Event) -> Option<String> {
    let max_breadcrumbs = 10;
    let mut lines = Vec::new();
    for breadcrumb in event.breadcrumbs.iter().rev() {
        let step = match (&breadcrumb.category, &breadcrumb.message) {
            (Some(category), Some(message)) => format!("{category}: {message}"),
            (Some(category), None) => category.clone(),
            (None, Some(message)) => message.clone(),
            (None, None) => continue,
        };
        let time = breadcrumb.time.as_deref().unwrap_or_default();
        let line = format!("{} {}", safe_line(time, 40), safe_line(&step, 300));
        lines.push(line.trim().to_string());
        if lines.len() == max_breadcrumbs {
            break;
        }
    }
    if lines.is_empty() {
        return None;
    }
    Some(data_block("breadcrumbs, newest first", &shorten_lines(lines, 2_000)))
}

/// A value that stands inside a sentence of the template, so it gets no block and is kept short instead.
fn short_text(text: &str, max_chars: usize) -> String {
    safe_line(text.trim(), max_chars)
}

fn safe_line(text: &str, max_chars: usize) -> String {
    without_query_strings(&clean_line(text, max_chars))
}
