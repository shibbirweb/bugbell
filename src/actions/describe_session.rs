use crate::actions::describe_issue::elapsed_text;
use crate::config::settings::OpenClaudeIn;
use crate::models::history::StartedSession;

/// One line of an issue's history, such as "Fix it, 2 days ago, terminal".
pub fn describe_session(session: &StartedSession, now: i64) -> String {
    let opened_in = match session.opened_in {
        OpenClaudeIn::Terminal => "terminal",
        OpenClaudeIn::ClaudeDesktop => "Claude Desktop",
    };
    format!(
        "{}, {}, {opened_in}",
        session.template,
        elapsed_text(now - session.started_at)
    )
}
