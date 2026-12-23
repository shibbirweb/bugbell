use std::sync::Arc;

use serde_json::Value;

use crate::models::event::StackFrame;
use crate::models::event_details::{
    DetailField, DetailedBreadcrumb, DetailedFrame, DetailedRequest, EventContext, EventDetails, Trace,
};
use crate::models::issue_details::{
    EventAttachment, EventCount, IssueActivity, IssueDetails, SuspectCommit, TagSpread, TagValueCount, UserFeedback,
};
use crate::support::errors::AppError;

/// Reads one event with everything Sentry sent. A missing key or a value of an unexpected type is left out, so one odd
/// part never hides the rest.
pub fn parse_event_details(body: &str) -> Result<EventDetails, AppError> {
    let event = read_object(body)?;
    let mut details = EventDetails {
        id: text_of(&event["eventID"]).or_else(|| text_of(&event["id"])),
        created_at: string_of(&event["dateCreated"]).or_else(|| string_of(&event["dateReceived"])),
        previous_event_id: string_of(&event["previousEventID"]),
        next_event_id: string_of(&event["nextEventID"]),
        evidence: items(&event["occurrence"]["evidenceDisplay"])
            .filter_map(|evidence| field(string_of(&evidence["name"])?, &evidence["value"]))
            .collect(),
        user: object_fields(&event["user"]),
        tags: items(&event["tags"])
            .filter_map(|tag| field(string_of(&tag["key"])?, &tag["value"]))
            .collect(),
        contexts: event_contexts(&event["contexts"]),
        additional_data: object_fields(&event["context"]),
        ..EventDetails::default()
    };
    details.other = other_fields(&event);
    for entry in items(&event["entries"]) {
        let data = &entry["data"];
        match entry["type"].as_str() {
            Some("exception") => details.exceptions = objects(&data["values"]).map(exception).collect(),
            Some("threads") => {
                let threads = objects(&data["values"]).map(thread);
                details.threads = threads.filter(|thread| !thread.frames.is_empty()).collect();
            }
            Some("stacktrace") => details.exceptions.push(Trace {
                frames: frames(data),
                ..Trace::default()
            }),
            Some("breadcrumbs") => details.breadcrumbs = objects(&data["values"]).map(breadcrumb).collect(),
            Some("request") => details.request = Some(request(data)),
            Some("message") => {
                details.message = text_of(&data["formatted"]).or_else(|| text_of(&data["message"]));
            }
            Some(kind) => details.other.extend(field(kind.to_string(), data)),
            None => {}
        }
    }
    Ok(details)
}

pub fn parse_issue_details(body: &str) -> Result<IssueDetails, AppError> {
    let issue = read_object(body)?;
    Ok(IssueDetails {
        event_count: number_of(&issue["count"]),
        user_count: number_of(&issue["userCount"]),
        first_seen: string_of(&issue["firstSeen"]),
        last_seen: string_of(&issue["lastSeen"]),
        first_release: string_of(&issue["firstRelease"]["version"]),
        last_release: string_of(&issue["lastRelease"]["version"]),
        last_24_hours: event_counts(&issue["stats"]["24h"]),
        last_30_days: event_counts(&issue["stats"]["30d"]),
        activity: items(&issue["activity"]).filter_map(issue_activity).collect(),
        user_report_count: number_of(&issue["userReportCount"]),
        other: other_issue_fields(&issue),
    })
}

pub fn parse_tag_spreads(body: &str) -> Result<Vec<TagSpread>, AppError> {
    Ok(read_list(body)?.iter().filter_map(tag_spread).collect())
}

pub fn parse_feedback(body: &str) -> Result<Vec<UserFeedback>, AppError> {
    let feedback = |report: &Value| {
        Some(UserFeedback {
            name: string_of(&report["name"]),
            email: string_of(&report["email"]),
            time: string_of(&report["dateCreated"]),
            comments: text_of(&report["comments"])?,
        })
    };
    Ok(read_list(body)?.iter().filter_map(feedback).collect())
}

pub fn parse_attachments(body: &str) -> Result<Vec<EventAttachment>, AppError> {
    let attachment = |attachment: &Value| {
        Some(EventAttachment {
            name: string_of(&attachment["name"])?,
            content_type: string_of(&attachment["mimetype"]),
            bytes: number_of(&attachment["size"]),
            time: string_of(&attachment["dateCreated"]),
            event_id: string_of(&attachment["event_id"]),
        })
    };
    Ok(read_list(body)?.iter().filter_map(attachment).collect())
}

pub fn parse_suspect_commits(body: &str) -> Result<Vec<SuspectCommit>, AppError> {
    let answer = read_object(body)?;
    let mut commits = Vec::new();
    for committer in items(&answer["committers"]) {
        let author = person_name(&committer["author"]);
        commits.extend(items(&committer["commits"]).filter_map(|commit| {
            Some(SuspectCommit {
                id: string_of(&commit["id"])?,
                message: text_of(&commit["message"]).unwrap_or_default(),
                author: author.clone(),
                time: string_of(&commit["dateCreated"]),
            })
        }));
    }
    Ok(commits)
}

fn exception(exception: &Value) -> Trace {
    let kind = string_of(&exception["type"]);
    let module = string_of(&exception["module"]);
    let mechanism = &exception["mechanism"];
    let handled = match mechanism["handled"].as_bool() {
        Some(true) => Some("Handled".to_string()),
        Some(false) => Some("Unhandled".to_string()),
        None => None,
    };
    let mechanism_name = string_of(&mechanism["type"]).map(|name| format!("mechanism {name}"));
    let notes: Vec<String> = [handled, mechanism_name, module].into_iter().flatten().collect();
    Trace {
        title: kind,
        message: text_of(&exception["value"]),
        note: (!notes.is_empty()).then(|| notes.join(", ")),
        frames: frames(&exception["stacktrace"]),
    }
}

fn thread(thread: &Value) -> Trace {
    let name = string_of(&thread["name"]).or_else(|| string_of(&thread["id"]));
    let is_crashed = thread["crashed"].as_bool() == Some(true);
    Trace {
        title: Some(format!("Thread {}", name.unwrap_or_default()).trim().to_string()),
        message: None,
        note: is_crashed.then(|| "Crashed".to_string()),
        frames: frames(&thread["stacktrace"]),
    }
}

fn frames(stacktrace: &Value) -> Vec<DetailedFrame> {
    let source_line = |line: &Value| Some((line[0].as_u64()?, line[1].as_str()?.to_string()));
    objects(&stacktrace["frames"])
        .map(|frame| DetailedFrame {
            frame: StackFrame {
                function: string_of(&frame["function"]).or_else(|| string_of(&frame["rawFunction"])),
                file: string_of(&frame["filename"])
                    .or_else(|| string_of(&frame["absPath"]))
                    .or_else(|| string_of(&frame["module"]))
                    .or_else(|| string_of(&frame["package"])),
                line: number_of(&frame["lineNo"]),
                column: number_of(&frame["colNo"]),
                is_in_app: frame["inApp"].as_bool().unwrap_or(false),
                source_lines: items(&frame["context"]).filter_map(source_line).collect(),
            },
            variables: object_fields(&frame["vars"]),
        })
        .collect()
}

fn breadcrumb(breadcrumb: &Value) -> DetailedBreadcrumb {
    DetailedBreadcrumb {
        time: string_of(&breadcrumb["timestamp"]),
        category: string_of(&breadcrumb["category"]).or_else(|| string_of(&breadcrumb["type"])),
        level: string_of(&breadcrumb["level"]),
        message: text_of(&breadcrumb["message"]),
        data: object_fields(&breadcrumb["data"]),
    }
}

fn request(request: &Value) -> DetailedRequest {
    DetailedRequest {
        method: string_of(&request["method"]),
        url: text_of(&request["url"]),
        query: pairs(&request["query"]),
        body: text_of(&request["data"]),
        headers: pairs(&request["headers"]),
        cookies: pairs(&request["cookies"]),
        environment: object_fields(&request["env"]),
    }
}

fn event_contexts(contexts: &Value) -> Vec<EventContext> {
    let Some(contexts) = contexts.as_object() else {
        return Vec::new();
    };
    contexts
        .iter()
        .map(|(name, context)| {
            let mut fields = pairs(context);
            // Sentry repeats the context's name as its type.
            fields.retain(|field| field.name != "type" || *field.value != **name);
            EventContext {
                name: name.clone(),
                fields,
            }
        })
        .filter(|context| !context.fields.is_empty())
        .collect()
}

fn other_fields(event: &Value) -> Vec<DetailField> {
    let shown_keys = [
        ("Title", "title"),
        ("Location", "location"),
        ("Culprit", "culprit"),
        ("Platform", "platform"),
        ("Event type", "type"),
        ("Release", "release"),
        ("Distribution", "dist"),
        ("Received", "dateReceived"),
        ("Size in bytes", "size"),
        ("SDK", "sdk"),
        ("Processing errors", "errors"),
        ("Fingerprints", "fingerprints"),
        ("Grouping", "groupingConfig"),
        ("Crash file", "crashFile"),
        ("Occurrence", "occurrence"),
        ("Measurements", "measurements"),
        ("Packages", "packages"),
        ("What Sentry removed or changed", "_meta"),
    ];
    shown_keys
        .into_iter()
        .filter_map(|(name, key)| field(name.to_string(), event.get(key)?))
        .collect()
}

fn other_issue_fields(issue: &Value) -> Vec<DetailField> {
    let shown_keys = [
        ("Culprit", "culprit"),
        ("Platform", "platform"),
        ("Type", "issueType"),
        ("Category", "issueCategory"),
        ("Substatus", "substatus"),
        ("Status details", "statusDetails"),
        ("Linked issues", "annotations"),
    ];
    let mut fields: Vec<DetailField> = shown_keys
        .into_iter()
        .filter_map(|(name, key)| field(name.to_string(), issue.get(key)?))
        .collect();
    for (name, key) in [("Participants", "participants"), ("Seen by", "seenBy")] {
        let people: Vec<String> = issue
            .get(key)
            .into_iter()
            .flat_map(items)
            .filter_map(person_name)
            .collect();
        if !people.is_empty() {
            fields.push(DetailField {
                name: name.to_string(),
                value: people.join(", ").into(),
            });
        }
    }
    fields
}

/// Sentry sends counts as pairs of a time and a number.
fn event_counts(counts: &Value) -> Vec<EventCount> {
    items(counts)
        .filter_map(|pair| {
            Some(EventCount {
                start: i64::try_from(number_of(&pair[0])?).ok()?,
                count: number_of(&pair[1])?,
            })
        })
        .collect()
}

fn issue_activity(activity: &Value) -> Option<IssueActivity> {
    Some(IssueActivity {
        kind: string_of(&activity["type"])?,
        author: person_name(&activity["user"]).or_else(|| person_name(&activity["sentry_app"])),
        time: string_of(&activity["dateCreated"]),
        data: activity["data"].clone(),
    })
}

fn tag_spread(tag: &Value) -> Option<TagSpread> {
    let values: Vec<TagValueCount> = items(&tag["topValues"])
        .filter_map(|value| {
            Some(TagValueCount {
                value: string_of(&value["name"])
                    .or_else(|| string_of(&value["value"]))
                    .unwrap_or_else(|| "(empty)".to_string()),
                count: number_of(&value["count"])?,
            })
        })
        .collect();
    let counted: u64 = values.iter().fold(0, |sum, value| sum.saturating_add(value.count));
    if counted == 0 {
        return None;
    }
    Some(TagSpread {
        key: string_of(&tag["key"])?,
        total: number_of(&tag["totalValues"]).unwrap_or(0).max(counted),
        values,
    })
}

fn person_name(person: &Value) -> Option<String> {
    ["name", "email", "username"]
        .into_iter()
        .find_map(|key| string_of(&person[key]))
}

/// Name and value pairs, which Sentry sends as an object, as a list of pairs, or as one text.
fn pairs(value: &Value) -> Vec<DetailField> {
    match value {
        Value::Array(list) => list
            .iter()
            .filter_map(|pair| field(string_of(&pair[0])?, &pair[1]))
            .collect(),
        Value::Object(_) => object_fields(value),
        _ => field(String::new(), value).into_iter().collect(),
    }
}

fn object_fields(value: &Value) -> Vec<DetailField> {
    value
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| field(name.clone(), value))
        .collect()
}

/// `None` for a value that says nothing: null, an empty text, list or object.
fn field(name: String, value: &Value) -> Option<DetailField> {
    Some(DetailField {
        name,
        value: text_of(value)?,
    })
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn objects(value: &Value) -> impl Iterator<Item = &Value> {
    items(value).filter(|item| item.is_object())
}

fn text_of(value: &Value) -> Option<Arc<str>> {
    string_of(value).map(Arc::from)
}

fn string_of(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) if text.trim().is_empty() => None,
        Value::String(text) => Some(text.clone()),
        Value::Array(list) if list.is_empty() => None,
        Value::Object(object) if object.is_empty() => None,
        Value::Bool(_) | Value::Number(_) => Some(value.to_string()),
        Value::Array(_) | Value::Object(_) => serde_json::to_string_pretty(value).ok(),
    }
}

/// Sentry sends some numbers as text.
fn number_of(value: &Value) -> Option<u64> {
    match value {
        Value::String(text) => text.trim().parse().ok(),
        Value::Number(number) => number.as_u64().or_else(|| {
            number
                .as_f64()
                .filter(|number| *number >= 0.)
                .map(|number| number as u64)
        }),
        _ => None,
    }
}

fn read_object(body: &str) -> Result<Value, AppError> {
    let value: Value = serde_json::from_str(body).map_err(unreadable)?;
    if !value.is_object() {
        return Err(AppError::SentryResponse {
            message: "expected an object".to_string(),
        });
    }
    Ok(value)
}

fn read_list(body: &str) -> Result<Vec<Value>, AppError> {
    serde_json::from_str(body).map_err(unreadable)
}

fn unreadable(error: serde_json::Error) -> AppError {
    AppError::SentryResponse {
        message: error.to_string(),
    }
}
