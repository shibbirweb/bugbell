use std::fmt::Write;
use std::path::Path;
use std::process::Command;

use crate::actions::build_prompt::safety_rules;
use crate::actions::quote_sentry_data::shorten_data_blocks;
use crate::services::opener::windows_link_command;
use crate::services::terminal::CommandSpec;
use crate::support::errors::AppError;

/// Opens a new Claude Code session in Claude Desktop with the prompt filled in: the system opener in the app, a
/// recorder in tests.
pub trait DesktopLauncher {
    fn open(&self, repo_path: &Path, prompt: &str) -> Result<(), AppError>;
}

/// The system whose opener hands the `claude://` link to Claude Desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopOs {
    MacOs,
    Windows,
    Linux,
}

/// Hands a `claude://code/new` link to the system opener, which starts Claude Desktop if it is not running.
pub struct ClaudeDesktop {
    desktop_os: DesktopOs,
}

impl ClaudeDesktop {
    pub fn new(desktop_os: DesktopOs) -> ClaudeDesktop {
        ClaudeDesktop { desktop_os }
    }

    pub fn for_this_os() -> ClaudeDesktop {
        if cfg!(target_os = "macos") {
            return ClaudeDesktop::new(DesktopOs::MacOs);
        }
        if cfg!(target_os = "windows") {
            return ClaudeDesktop::new(DesktopOs::Windows);
        }
        ClaudeDesktop::new(DesktopOs::Linux)
    }
}

impl DesktopLauncher for ClaudeDesktop {
    fn open(&self, repo_path: &Path, prompt: &str) -> Result<(), AppError> {
        if !repo_path.is_dir() {
            return Err(AppError::RepoFolderMissing {
                repo_path: repo_path.to_path_buf(),
            });
        }
        let link = match self.desktop_os {
            DesktopOs::Windows => windows_desktop_link(prompt, repo_path),
            DesktopOs::MacOs | DesktopOs::Linux => desktop_link(prompt, repo_path),
        };
        let command_spec = desktop_open_command(self.desktop_os, &link);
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

/// The documented Claude Desktop link for a new Claude Code session: `claude://code/new?q=<prompt>&folder=<repo>`,
/// both values URL-encoded. Claude Desktop cuts `q` at about 14,000 characters, so a longer prompt is shortened
/// first.
pub fn desktop_link(prompt: &str, repo_path: &Path) -> String {
    link_with_prompt(prompt, repo_path, 13_000)
}

/// The same link, kept short enough for a Windows command line, which holds 32,767 characters. Encoding makes a prompt up
/// to several times longer, so it is shortened until the link fits.
pub fn windows_desktop_link(prompt: &str, repo_path: &Path) -> String {
    let max_link_chars = 30_000;
    let mut max_prompt_chars = 13_000;
    loop {
        let link = link_with_prompt(prompt, repo_path, max_prompt_chars);
        if link.len() <= max_link_chars || max_prompt_chars < 1_000 {
            return link;
        }
        max_prompt_chars = max_prompt_chars * 4 / 5;
    }
}

fn link_with_prompt(prompt: &str, repo_path: &Path, max_prompt_chars: usize) -> String {
    format!(
        "claude://code/new?q={}&folder={}",
        url_encode(&shorten_prompt(prompt, max_prompt_chars)),
        url_encode(&repo_path.display().to_string()),
    )
}

/// Fits a prompt into `max_chars` characters. Blocks of Sentry data, such as a stack trace, are shortened first, wherever
/// they stand. A prompt that is still longer keeps the safety block and everything after it (the
/// task and the note) whole and cuts the issue details before it short; a prompt without the safety block is cut at
/// the end.
pub fn shorten_prompt(prompt: &str, max_chars: usize) -> String {
    if prompt.chars().count() <= max_chars {
        return prompt.to_string();
    }
    let prompt = shorten_data_blocks(prompt, max_chars);
    if prompt.chars().count() <= max_chars {
        return prompt;
    }
    let Some(safety_start) = prompt.find(safety_rules()) else {
        return first_chars(&prompt, max_chars);
    };
    let (issue_details, kept_part) = prompt.split_at(safety_start);
    let shortened_marker =
        "\n[Issue details shortened to fit the Claude Desktop link. Read the full issue in Sentry.]\n\n";
    let details_budget = max_chars.saturating_sub(kept_part.chars().count() + shortened_marker.chars().count());
    if details_budget == 0 {
        return first_chars(kept_part, max_chars);
    }
    format!(
        "{}{shortened_marker}{kept_part}",
        first_chars(issue_details, details_budget).trim_end()
    )
}

/// The command that opens a link with the system opener.
pub fn desktop_open_command(desktop_os: DesktopOs, link: &str) -> CommandSpec {
    let program = match desktop_os {
        DesktopOs::MacOs => "open",
        DesktopOs::Windows => return windows_link_command(link),
        DesktopOs::Linux => "xdg-open",
    };
    CommandSpec {
        program: program.to_string(),
        args: vec![link.to_string()],
    }
}

/// Percent-encodes every byte except the unreserved characters `A-Z a-z 0-9 - . _ ~`, so spaces become `%20`.
fn url_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn first_chars(text: &str, char_count: usize) -> String {
    text.chars().take(char_count).collect()
}
