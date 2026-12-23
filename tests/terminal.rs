use std::fs;
use std::path::{Path, PathBuf};

use app::services::terminal::{
    CommandSpec, Launcher, LinuxTerminal, TargetOs, TerminalLauncher, find_linux_terminal, launch_command,
    write_prompt_file,
};
use app::support::errors::AppError;
use app::testing::TempDir;

fn tricky_repo() -> PathBuf {
    PathBuf::from("/tmp/bugbell check/it's here")
}

fn tricky_prompt_file() -> PathBuf {
    PathBuf::from("/tmp/bugbell check/it's here/prompt.md")
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn mac_os_command_runs_claude_in_a_new_terminal_window_with_quoted_paths() {
    let command = launch_command(TargetOs::MacOs, &tricky_repo(), &tricky_prompt_file(), "claude");

    let do_script = r##"tell application "Terminal" to do script "cd '/tmp/bugbell check/it'\\''s here' && claude \"$(cat '/tmp/bugbell check/it'\\''s here/prompt.md')\"""##;
    assert_eq!(
        command,
        CommandSpec {
            program: "osascript".to_string(),
            args: strings(&["-e", do_script, "-e", r#"tell application "Terminal" to activate"#,]),
        }
    );
}

#[test]
fn mac_os_command_escapes_backslashes_and_quotes_in_the_claude_command() {
    let command = launch_command(
        TargetOs::MacOs,
        Path::new("/tmp"),
        Path::new("/tmp/prompt.md"),
        r#"printf '%s\n'"#,
    );

    let do_script =
        r##"tell application "Terminal" to do script "cd '/tmp' && printf '%s\\n' \"$(cat '/tmp/prompt.md')\"""##;
    assert_eq!(command.args[1], do_script);
}

#[test]
fn linux_command_runs_claude_through_sh_and_keeps_the_window_open() {
    let expected_script = r#"cd '/tmp/bugbell check/it'\''s here' && claude "$(cat '/tmp/bugbell check/it'\''s here/prompt.md')"; exec "${SHELL:-sh}""#;

    for (terminal, program, flag) in [
        (LinuxTerminal::XTerminalEmulator, "x-terminal-emulator", "-e"),
        (LinuxTerminal::GnomeTerminal, "gnome-terminal", "--"),
        (LinuxTerminal::Konsole, "konsole", "-e"),
        (LinuxTerminal::Xterm, "xterm", "-e"),
    ] {
        let command = launch_command(
            TargetOs::Linux { terminal },
            &tricky_repo(),
            &tricky_prompt_file(),
            "claude",
        );

        assert_eq!(
            command,
            CommandSpec {
                program: program.to_string(),
                args: strings(&[flag, "sh", "-c", expected_script]),
            },
            "{terminal:?}"
        );
    }
}

#[test]
fn windows_command_starts_powershell_in_the_repo_and_never_has_the_prompt_on_its_command_line() {
    let command = launch_command(
        TargetOs::Windows,
        Path::new(r"C:\Users\me\My Repos\it's here"),
        Path::new(r"C:\Users\me\AppData\prompts\WEB-1-100.md"),
        "claude --model opus",
    );

    assert_eq!(command.program, "powershell");
    assert_eq!(command.args[..3], strings(&["-NoLogo", "-NoExit", "-Command"]));
    assert_eq!(command.args.len(), 4);
    let script = &command.args[3];
    assert!(
        script.starts_with(r"Set-Location -LiteralPath 'C:\Users\me\My Repos\it''s here'; "),
        "{script}"
    );
    assert!(
        script.contains(r"$promptFile = 'C:\Users\me\AppData\prompts\WEB-1-100.md'; "),
        "{script}"
    );
    assert!(script.ends_with("; claude --model opus $task"), "{script}");
}

/// Text that a shell would act on: quotes, variables, command substitution, and what `cmd` reads as commands.
fn tricky_prompt(marker_file: &Path) -> String {
    let marker = marker_file.display();
    format!(
        "Fix \"it's\" 100% %PATH% ^caret & $HOME `whoami` $(whoami) \\\" C:\\dir\\ über\n\
         \" & echo run > \"{marker}\" & \"\n\
         '; echo run > '{marker}'; '\n\
         $(echo run > '{marker}') `echo run > '{marker}'` | <in >out !x! ; end\\"
    )
}

/// Runs the script of the Linux terminal command without the terminal, with a stand-in for Claude Code.
#[cfg(unix)]
#[test]
fn the_shell_passes_a_tricky_prompt_on_as_one_text_and_runs_no_part_of_it() {
    use std::os::unix::fs::PermissionsExt as _;

    let temp = TempDir::new("terminal shell's");
    let repo = temp.path().join("my $repo & more");
    fs::create_dir_all(&repo).unwrap();
    let marker_file = temp.path().join("marker");
    let prompt = tricky_prompt(&marker_file);
    let prompt_file = write_prompt_file(&temp.path().join("prompts"), "WEB-1", &prompt, 5).unwrap();
    let claude_file = temp.path().join("claude");
    fs::write(
        &claude_file,
        "#!/bin/sh\npwd > \"$0.folder\"\nprintf '%s' \"$#\" > \"$0.count\"\nprintf '%s' \"$1\" > \"$0.prompt\"\n",
    )
    .unwrap();
    fs::set_permissions(&claude_file, fs::Permissions::from_mode(0o755)).unwrap();
    let command = launch_command(
        TargetOs::Linux {
            terminal: LinuxTerminal::Xterm,
        },
        &repo,
        &prompt_file,
        "claude",
    );

    let status = std::process::Command::new(&command.args[1])
        .args(&command.args[2..])
        .env("PATH", format!("{}:/usr/bin:/bin", temp.path().display()))
        .env("SHELL", "true")
        .status()
        .unwrap();

    assert!(status.success());
    assert_eq!(fs::read_to_string(temp.path().join("claude.prompt")).unwrap(), prompt);
    assert_eq!(fs::read_to_string(temp.path().join("claude.count")).unwrap(), "1");
    let folder = fs::read_to_string(temp.path().join("claude.folder")).unwrap();
    assert!(folder.trim_end().ends_with("my $repo & more"), "{folder}");
    assert!(!marker_file.exists());
}

/// Runs the real Windows PowerShell with the script Bugbell gives it, with stand-ins for Claude Code.
#[cfg(windows)]
mod windows_powershell {
    use std::process::Command;

    use super::*;

    /// A program that writes the arguments it gets to `received.txt` next to itself, one after the other.
    fn build_stand_in(program_file: &Path) {
        let source_file = program_file.with_extension("rs");
        fs::write(
            &source_file,
            "fn main() {\n    let arguments: Vec<String> = std::env::args().skip(1).collect();\n    \
             let folder = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();\n    \
             std::fs::write(folder.join(\"received.txt\"), arguments.join(\"\\u{1f}\")).unwrap();\n}\n",
        )
        .unwrap();
        let status = Command::new("rustc")
            .arg("-o")
            .arg(program_file)
            .arg(&source_file)
            .status()
            .unwrap();
        assert!(status.success());
    }

    fn received(folder: &Path) -> Vec<String> {
        let text = fs::read_to_string(folder.join("received.txt")).unwrap();
        text.split('\u{1f}').map(str::to_string).collect()
    }

    fn run_script(repo: &Path, prompt_file: &Path, claude_command: &str, program_dir: &Path) {
        let command = launch_command(TargetOs::Windows, repo, prompt_file, claude_command);
        let args = command.args.iter().filter(|arg| *arg != "-NoExit");
        let path_value = std::env::var("PATH").unwrap();
        let output = Command::new(&command.program)
            .args(args)
            .env("PATH", format!("{};{path_value}", program_dir.display()))
            .output()
            .unwrap();
        assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    }

    #[test]
    fn claude_exe_gets_a_tricky_prompt_as_one_text() {
        let temp = TempDir::new("powershell it's 100% & exe");
        let marker_file = temp.path().join("marker");
        build_stand_in(&temp.path().join("claude.exe"));
        let tricky_prompt = tricky_prompt(&marker_file);
        let quoted_words = "\"only quoted words\"".to_string();
        let quoted_words_after_a_space = format!(" {quoted_words}");

        for (prompt, received_prompt) in [
            (&tricky_prompt, &tricky_prompt),
            (&quoted_words, &quoted_words_after_a_space),
        ] {
            let prompt_file = write_prompt_file(&temp.path().join("prompts"), "WEB-1", prompt, 5).unwrap();

            run_script(temp.path(), &prompt_file, "claude --model opus", temp.path());

            assert_eq!(received(temp.path()), strings(&["--model", "opus", received_prompt]));
            assert!(!marker_file.exists());
        }
    }

    #[test]
    fn a_batch_file_only_gets_the_name_of_the_prompt_file() {
        let temp = TempDir::new("powershell & cmd");
        let marker_file = temp.path().join("marker");
        build_stand_in(&temp.path().join("stand-in.exe"));
        fs::write(temp.path().join("claude.cmd"), "@\"%~dp0stand-in.exe\" %*\r\n").unwrap();
        let prompt = tricky_prompt(&marker_file);
        let prompt_file = write_prompt_file(&temp.path().join("prompts"), "WEB-1", &prompt, 5).unwrap();
        let claude_command = format!("& '{}'", temp.path().join("claude.cmd").display());

        run_script(temp.path(), &prompt_file, &claude_command, temp.path());

        let expected = format!("Read the file {} and do the task in it.", prompt_file.display());
        assert_eq!(received(temp.path()), vec![expected]);
        assert!(!marker_file.exists());
    }

    #[test]
    fn a_prompt_too_long_for_a_command_line_is_named_instead() {
        let temp = TempDir::new("powershell-long");
        build_stand_in(&temp.path().join("claude.exe"));
        let prompt_file =
            write_prompt_file(&temp.path().join("prompts"), "WEB-1", &"a \"b\" ".repeat(10_000), 5).unwrap();

        run_script(temp.path(), &prompt_file, "claude", temp.path());

        let expected = format!("Read the file {} and do the task in it.", prompt_file.display());
        assert_eq!(received(temp.path()), vec![expected]);
    }
}

#[test]
fn claude_command_with_arguments_is_kept_as_written() {
    let command = launch_command(
        TargetOs::Linux {
            terminal: LinuxTerminal::Xterm,
        },
        Path::new("/repo"),
        Path::new("/prompt.md"),
        "claude --model opus",
    );

    assert!(command.args[3].starts_with(r#"cd '/repo' && claude --model opus "$(cat '/prompt.md')""#));
}

#[test]
fn linux_terminal_is_the_first_known_one_found_in_the_folders() {
    let temp = TempDir::new("terminal-path");
    let first_dir = temp.path().join("bin-one");
    let second_dir = temp.path().join("bin-two");
    fs::create_dir_all(&first_dir).unwrap();
    fs::create_dir_all(&second_dir).unwrap();
    fs::write(first_dir.join("xterm"), "").unwrap();
    fs::write(second_dir.join("konsole"), "").unwrap();

    let found = find_linux_terminal(&[first_dir, second_dir]);

    assert_eq!(found, Some(LinuxTerminal::Konsole));
}

#[test]
fn no_linux_terminal_found_gives_none() {
    let temp = TempDir::new("terminal-none");
    fs::create_dir_all(temp.path().join("xterm")).unwrap();

    assert_eq!(find_linux_terminal(&[temp.path().to_path_buf()]), None);
    assert_eq!(find_linux_terminal(&[]), None);
}

#[test]
fn prompt_file_is_named_after_the_short_id_and_time() {
    let temp = TempDir::new("prompt-file");
    let prompts_dir = temp.path().join("prompts");

    let prompt_file = write_prompt_file(&prompts_dir, "WEB-1A", "line one\nline two", 1_766_000_000).unwrap();

    assert_eq!(prompt_file, prompts_dir.join("WEB-1A-1766000000.md"));
    assert_eq!(fs::read_to_string(&prompt_file).unwrap(), "line one\nline two");
}

#[test]
fn prompt_file_name_never_leaves_the_prompts_folder() {
    let temp = TempDir::new("prompt-file-safe");
    let prompts_dir = temp.path().join("prompts");

    let prompt_file = write_prompt_file(&prompts_dir, "../WEB 1", "text", 5).unwrap();
    let empty_id_file = write_prompt_file(&prompts_dir, "", "text", 6).unwrap();

    assert_eq!(prompt_file, prompts_dir.join("___WEB_1-5.md"));
    assert_eq!(empty_id_file, prompts_dir.join("issue-6.md"));
}

#[test]
fn writing_a_prompt_file_deletes_prompt_files_older_than_30_days() {
    let temp = TempDir::new("prompt-cleanup");
    let prompts_dir = temp.path().join("prompts");
    fs::create_dir_all(&prompts_dir).unwrap();
    let now = 10_000_000;
    let day = 24 * 60 * 60;
    let old_file = prompts_dir.join(format!("WEB-1-{}.md", now - 31 * day));
    let edge_file = prompts_dir.join(format!("WEB-2-{}.md", now - 30 * day));
    let recent_file = prompts_dir.join(format!("WEB-3-{}.md", now - 29 * day));
    let other_file = prompts_dir.join("notes.txt");
    for file in [&old_file, &edge_file, &recent_file, &other_file] {
        fs::write(file, "text").unwrap();
    }

    let new_file = write_prompt_file(&prompts_dir, "WEB-4", "text", now).unwrap();

    assert!(!old_file.exists());
    assert!(edge_file.exists());
    assert!(recent_file.exists());
    assert!(other_file.exists());
    assert!(new_file.exists());
}

#[test]
fn launcher_refuses_a_missing_repo_folder_before_starting_anything() {
    let temp = TempDir::new("launcher-missing");
    let missing_repo = temp.path().join("no-such-repo");
    let launcher = TerminalLauncher::new(Some(TargetOs::MacOs));

    let result = launcher.open(&missing_repo, &temp.path().join("prompt.md"), "claude");

    assert_eq!(
        result,
        Err(AppError::RepoFolderMissing {
            repo_path: missing_repo,
        })
    );
}

#[test]
fn launcher_without_a_terminal_reports_it() {
    let temp = TempDir::new("launcher-no-terminal");
    let launcher = TerminalLauncher::new(None);

    let result = launcher.open(temp.path(), &temp.path().join("prompt.md"), "claude");

    assert_eq!(result, Err(AppError::NoTerminal));
}

#[test]
fn errors_read_well_in_the_status_line() {
    assert_eq!(
        AppError::RepoFolderMissing {
            repo_path: PathBuf::from("/path/to/repo"),
        }
        .to_string(),
        "repo folder /path/to/repo does not exist"
    );
    assert_eq!(AppError::NoTerminal.to_string(), "no supported terminal found on PATH");
}
