use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::actions::quote_sentry_data::without_query_strings;
use crate::models::event::{Breadcrumb, Event, EventException, EventRequest, EventTag, StackFrame, is_sentry_uuid};
use crate::services::sentry::lenient;
use crate::support::errors::AppError;

/// Reads one event. A missing key or a value of an unexpected type is left out, so one odd part never hides the rest.
pub fn parse_event(body: &str) -> Result<Event, AppError> {
    let event: SentryEventJson = serde_json::from_str(body).map_err(|error| AppError::SentryResponse {
        message: error.to_string(),
    })?;
    Ok(event.into_event())
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SentryEventJson {
    #[serde(rename = "eventID", deserialize_with = "lenient")]
    event_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    date_created: Option<String>,
    #[serde(deserialize_with = "lenient")]
    release: Option<ReleaseJson>,
    #[serde(deserialize_with = "lenient")]
    contexts: Option<Value>,
    #[serde(deserialize_with = "lenient")]
    tags: Option<Vec<Value>>,
    #[serde(deserialize_with = "lenient")]
    entries: Option<Vec<Value>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ReleaseJson {
    #[serde(deserialize_with = "lenient")]
    version: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct TagJson {
    #[serde(deserialize_with = "lenient")]
    key: Option<String>,
    #[serde(deserialize_with = "lenient")]
    value: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct EntryJson {
    #[serde(rename = "type", deserialize_with = "lenient")]
    kind: Option<String>,
    data: Value,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ValuesJson {
    #[serde(deserialize_with = "lenient")]
    values: Option<Vec<Value>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ExceptionJson {
    #[serde(rename = "type", deserialize_with = "lenient")]
    kind: Option<String>,
    #[serde(deserialize_with = "lenient")]
    value: Option<String>,
    #[serde(deserialize_with = "lenient")]
    stacktrace: Option<StacktraceJson>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct StacktraceJson {
    #[serde(deserialize_with = "lenient")]
    frames: Option<Vec<Value>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct FrameJson {
    #[serde(deserialize_with = "lenient")]
    function: Option<String>,
    #[serde(deserialize_with = "lenient")]
    filename: Option<String>,
    #[serde(deserialize_with = "lenient")]
    module: Option<String>,
    #[serde(deserialize_with = "lenient")]
    line_no: Option<u64>,
    #[serde(deserialize_with = "lenient")]
    col_no: Option<u64>,
    #[serde(deserialize_with = "lenient")]
    in_app: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    context: Option<Vec<Value>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct BreadcrumbJson {
    #[serde(deserialize_with = "lenient")]
    timestamp: Option<String>,
    #[serde(deserialize_with = "lenient")]
    category: Option<String>,
    #[serde(deserialize_with = "lenient")]
    message: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RequestJson {
    #[serde(deserialize_with = "lenient")]
    method: Option<String>,
    #[serde(deserialize_with = "lenient")]
    url: Option<String>,
}

impl SentryEventJson {
    fn into_event(self) -> Event {
        let tags: Vec<EventTag> = read_each::<TagJson>(self.tags)
            .into_iter()
            .filter_map(|tag| {
                Some(EventTag {
                    key: filled(tag.key)?,
                    value: filled(tag.value)?,
                })
            })
            .collect();
        let replay_context_id = self
            .contexts
            .as_ref()
            .and_then(|contexts| contexts.pointer("/replay/replay_id"))
            .and_then(Value::as_str);
        let replay_tag_id = tags
            .iter()
            .find(|tag| tag.key == "replayId")
            .map(|tag| tag.value.as_str());
        let replay_id = [replay_context_id, replay_tag_id]
            .into_iter()
            .flatten()
            .find(|replay_id| is_sentry_uuid(replay_id))
            .map(str::to_string);
        let mut event = Event {
            id: filled(self.event_id),
            created_at: filled(self.date_created),
            release: self.release.and_then(|release| filled(release.version)),
            tags,
            replay_id,
            ..Event::default()
        };
        for entry in read_each::<EntryJson>(self.entries) {
            match entry.kind.as_deref() {
                Some("exception") => {
                    let exceptions = read_values::<ExceptionJson>(entry.data);
                    event.exceptions = exceptions.into_iter().map(ExceptionJson::into_exception).collect();
                }
                Some("breadcrumbs") => {
                    let breadcrumbs = read_values::<BreadcrumbJson>(entry.data);
                    event.breadcrumbs = breadcrumbs.into_iter().map(BreadcrumbJson::into_breadcrumb).collect();
                }
                Some("request") => {
                    event.request = serde_json::from_value::<RequestJson>(entry.data)
                        .ok()
                        .and_then(RequestJson::into_request);
                }
                _ => {}
            }
        }
        event
    }
}

impl ExceptionJson {
    fn into_exception(self) -> EventException {
        let frames = self.stacktrace.and_then(|stacktrace| stacktrace.frames);
        EventException {
            kind: filled(self.kind),
            message: filled(self.value),
            frames: read_each::<FrameJson>(frames)
                .into_iter()
                .map(FrameJson::into_frame)
                .collect(),
        }
    }
}

impl FrameJson {
    fn into_frame(self) -> StackFrame {
        StackFrame {
            function: filled(self.function),
            file: filled(self.filename).or_else(|| filled(self.module)),
            line: self.line_no,
            column: self.col_no,
            is_in_app: self.in_app.unwrap_or(false),
            source_lines: read_each(self.context),
        }
    }
}

impl BreadcrumbJson {
    fn into_breadcrumb(self) -> Breadcrumb {
        Breadcrumb {
            time: filled(self.timestamp),
            category: filled(self.category),
            message: filled(self.message),
        }
    }
}

impl RequestJson {
    fn into_request(self) -> Option<EventRequest> {
        let url = filled(self.url)?;
        let address = url.split(['?', '#']).next().unwrap_or_default();
        Some(EventRequest {
            method: filled(self.method),
            url: without_query_strings(address),
        })
    }
}

fn read_values<T: DeserializeOwned>(data: Value) -> Vec<T> {
    let list: ValuesJson = serde_json::from_value(data).unwrap_or_default();
    read_each(list.values)
}

fn read_each<T: DeserializeOwned>(items: Option<Vec<Value>>) -> Vec<T> {
    items
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| serde_json::from_value(item).ok())
        .collect()
}

fn filled(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.trim().is_empty())
}
