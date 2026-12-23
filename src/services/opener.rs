use std::process::Command;

use crate::services::terminal::CommandSpec;
use crate::support::errors::AppError;

/// Opens a Sentry page in the default browser: the system opener in the app, a recorder in tests.
pub trait LinkOpener {
    fn open(&self, link: &str) -> Result<(), AppError>;
}

pub struct SystemLinkOpener;

impl LinkOpener for SystemLinkOpener {
    fn open(&self, link: &str) -> Result<(), AppError> {
        let command_spec = open_link_command(link)?;
        let mut command = Command::new(&command_spec.program);
        command.args(&command_spec.args);
        #[cfg(target_os = "linux")]
        crate::services::graphics::keep_choice_from(&mut command);
        let mut child = command.spawn().map_err(|error| AppError::LaunchFailed {
            program: command_spec.program.clone(),
            message: error.to_string(),
        })?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

/// The system opener for a web link. Only `http` and `https` links are opened, so a link from a Sentry response
/// can never start a program or open a local file.
pub fn open_link_command(link: &str) -> Result<CommandSpec, AppError> {
    if !is_web_link(link) {
        return Err(AppError::InvalidLink { link: link.to_string() });
    }
    if cfg!(target_os = "windows") {
        return Ok(windows_link_command(link));
    }
    let program = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    Ok(CommandSpec {
        program: program.to_string(),
        args: vec![link.to_string()],
    })
}

/// Hands a link to the program Windows has for it. `explorer` drops links with a query, and `cmd /c start` splits them at
/// their `&`.
pub fn windows_link_command(link: &str) -> CommandSpec {
    CommandSpec {
        program: "rundll32".to_string(),
        args: vec!["url.dll,FileProtocolHandler".to_string(), link.to_string()],
    }
}

pub fn is_web_link(link: &str) -> bool {
    let has_web_scheme = link.starts_with("https://") || link.starts_with("http://");
    has_web_scheme
        && !link
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
}
