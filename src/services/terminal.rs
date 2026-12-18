use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::support::errors::AppError;

/// Opens Claude Code in a terminal in the repo folder with the prompt file: a real terminal in the app, a
/// recorder in tests.
pub trait Launcher {
    fn open(&self, repo_path: &Path, prompt_file: &Path, claude_command: &str) -> Result<(), AppError>;
}

/// The system the terminal command is built for. On Linux it carries the terminal found on PATH.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetOs {
    MacOs,
    Linux { terminal: LinuxTerminal },
    Windows,
}

/// The Linux terminals Bugbell knows how to start, in the order it looks for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxTerminal {
    XTerminalEmulator,
    GnomeTerminal,
    Konsole,
    Xterm,
}

/// A program and its arguments, ready for `std::process::Command`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
}

/// Starts Claude Code in a new window of the system terminal.
pub struct TerminalLauncher {
    target_os: Option<TargetOs>,
}

impl LinuxTerminal {
    pub fn all() -> [LinuxTerminal; 4] {
        [
            LinuxTerminal::XTerminalEmulator,
            LinuxTerminal::GnomeTerminal,
            LinuxTerminal::Konsole,
            LinuxTerminal::Xterm,
        ]
    }

    pub fn program(self) -> &'static str {
        match self {
            LinuxTerminal::XTerminalEmulator => "x-terminal-emulator",
            LinuxTerminal::GnomeTerminal => "gnome-terminal",
            LinuxTerminal::Konsole => "konsole",
            LinuxTerminal::Xterm => "xterm",
        }
    }

    fn run_flag(self) -> &'static str {
        match self {
            LinuxTerminal::GnomeTerminal => "--",
            LinuxTerminal::XTerminalEmulator | LinuxTerminal::Konsole | LinuxTerminal::Xterm => "-e",
        }
    }
}

impl TerminalLauncher {
    /// `None` means no supported terminal was found; `open` then returns `AppError::NoTerminal`.
    pub fn new(target_os: Option<TargetOs>) -> TerminalLauncher {
        TerminalLauncher { target_os }
    }

    pub fn for_this_os() -> TerminalLauncher {
        if cfg!(target_os = "macos") {
            return TerminalLauncher::new(Some(TargetOs::MacOs));
        }
        if cfg!(target_os = "windows") {
            return TerminalLauncher::new(Some(TargetOs::Windows));
        }
        let search_dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|path_value| std::env::split_paths(&path_value).collect())
            .unwrap_or_default();
        let target_os = find_linux_terminal(&search_dirs).map(|terminal| TargetOs::Linux { terminal });
        TerminalLauncher::new(target_os)
    }
}

impl Launcher for TerminalLauncher {
    fn open(&self, repo_path: &Path, prompt_file: &Path, claude_command: &str) -> Result<(), AppError> {
        if !repo_path.is_dir() {
            return Err(AppError::RepoFolderMissing {
                repo_path: repo_path.to_path_buf(),
            });
        }
        let Some(target_os) = self.target_os else {
            return Err(AppError::NoTerminal);
        };
        let command_spec = launch_command(target_os, repo_path, prompt_file, claude_command);
        let mut child = Command::new(&command_spec.program)
            .args(&command_spec.args)
            .spawn()
            .map_err(|error| AppError::LaunchFailed {
                program: command_spec.program.clone(),
                message: error.to_string(),
            })?;
        // Some terminals (xterm) run until their window closes; wait on another thread so the caller never blocks
        // and the finished process is reaped.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

/// The command that opens a new terminal window in `repo_path` running `<claude_command> "<prompt file text>"`.
/// The prompt is read from the file by the shell, so multi-line prompts need no quoting on the command line.
pub fn launch_command(target_os: TargetOs, repo_path: &Path, prompt_file: &Path, claude_command: &str) -> CommandSpec {
    let repo_text = repo_path.display().to_string();
    let prompt_file_text = prompt_file.display().to_string();
    match target_os {
        TargetOs::MacOs => {
            let shell_command = format!(
                "cd {} && {claude_command} \"$(cat {})\"",
                shell_quote(&repo_text),
                shell_quote(&prompt_file_text),
            );
            CommandSpec {
                program: "osascript".to_string(),
                args: vec![
                    "-e".to_string(),
                    format!(
                        "tell application \"Terminal\" to do script {}",
                        applescript_string(&shell_command)
                    ),
                    "-e".to_string(),
                    "tell application \"Terminal\" to activate".to_string(),
                ],
            }
        }
        TargetOs::Linux { terminal } => {
            let shell_script = format!(
                "cd {} && {claude_command} \"$(cat {})\"; exec \"${{SHELL:-sh}}\"",
                shell_quote(&repo_text),
                shell_quote(&prompt_file_text),
            );
            CommandSpec {
                program: terminal.program().to_string(),
                args: vec![
                    terminal.run_flag().to_string(),
                    "sh".to_string(),
                    "-c".to_string(),
                    shell_script,
                ],
            }
        }
        TargetOs::Windows => {
            let powershell_command = format!(
                "Set-Location -LiteralPath {}; {claude_command} (Get-Content -Raw -LiteralPath {})",
                powershell_quote(&repo_text),
                powershell_quote(&prompt_file_text),
            );
            CommandSpec {
                program: "cmd".to_string(),
                args: vec![
                    "/c".to_string(),
                    "start".to_string(),
                    String::new(),
                    "powershell".to_string(),
                    "-NoExit".to_string(),
                    "-Command".to_string(),
                    powershell_command,
                ],
            }
        }
    }
}

/// The first known terminal found in the given folders (normally the folders on PATH).
pub fn find_linux_terminal(search_dirs: &[PathBuf]) -> Option<LinuxTerminal> {
    LinuxTerminal::all().into_iter().find(|terminal| {
        search_dirs
            .iter()
            .any(|folder| folder.join(terminal.program()).is_file())
    })
}

/// Writes the prompt to `<prompts_dir>/<short_id>-<now>.md` and returns its path. Prompt files older than 30 days
/// are deleted first.
pub fn write_prompt_file(prompts_dir: &Path, short_id: &str, prompt: &str, now: i64) -> Result<PathBuf, AppError> {
    fs::create_dir_all(prompts_dir).map_err(|error| AppError::io(prompts_dir, &error))?;
    remove_old_prompt_files(prompts_dir, now)?;
    let prompt_file = prompts_dir.join(format!("{}-{now}.md", file_safe_short_id(short_id)));
    fs::write(&prompt_file, prompt).map_err(|error| AppError::io(&prompt_file, &error))?;
    Ok(prompt_file)
}

fn remove_old_prompt_files(prompts_dir: &Path, now: i64) -> Result<(), AppError> {
    let oldest_kept = now - 30 * 24 * 60 * 60;
    let entries = fs::read_dir(prompts_dir).map_err(|error| AppError::io(prompts_dir, &error))?;
    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().into_owned();
        let Some(written_at) = prompt_file_time(&file_name) else {
            continue;
        };
        if written_at < oldest_kept {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
}

/// The unix time in a prompt file name `<short_id>-<unix>.md`, or `None` for any other file.
fn prompt_file_time(file_name: &str) -> Option<i64> {
    let stem = file_name.strip_suffix(".md")?;
    let (_, time_text) = stem.rsplit_once('-')?;
    time_text.parse().ok()
}

fn file_safe_short_id(short_id: &str) -> String {
    let safe: String = short_id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if safe.is_empty() {
        return "issue".to_string();
    }
    safe
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn applescript_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn powershell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}
