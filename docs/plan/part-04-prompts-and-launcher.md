# Part 4: prompts and launcher

## Goal

The prompt text for each action, prompt files, the terminal launcher for macOS, Windows and Linux, and the `Watcher` service that ties the services together for one poll and one user action. With tests. The UI uses these in part 5.

## Read first

- `README.md` (Rules, Decisions D4, D6, D10).
- `facts.md`.
- `AGENTS.md`, `src/services/terminal.rs`, `src/services/notifier.rs`, `src/models/issue.rs`, `src/actions/reconcile_assignments.rs`.

## Known facts

- The Claude Code CLI accepts a first prompt as an argument: `claude "<prompt>"` (on PATH, README Base). Unverified: that `claude "$(cat file)"` keeps newlines; check in step 6.
- macOS Terminal can run a command in a new window with `osascript -e 'tell application "Terminal" to do script "<cmd>"'` followed by `activate`. Unverified on this machine; check in step 6.

## Steps

1. `src/actions/build_prompt.rs`: `build_prompt(action, issue, repo_path) -> String`, generic text with no company names. Every prompt starts with the same header and safety block:
   - Issue: short id, title, project, culprit, level, events and users count, first and last seen, permalink.
   - "Read the issue with the Sentry tools (start from the permalink) before anything else."
   - Safety (D6): "Before switching branches or editing any file, run `git status` and check the current branch. If there are uncommitted changes, or the branch belongs to another task, stop and ask me what to do. Follow this repository's own instructions (CLAUDE.md or AGENTS.md) for branch names, commits and style. Do not commit or push unless I say so."
   Then one block per action:
   - Verify it's real: decide whether this is a real bug, noise, a bot, or already fixed: event trend, releases, environments, affected users, and whether the code path still exists on the current main branch. No code changes. End with a short verdict.
   - Reproduce locally: find the steps and data that trigger it, reproduce it in the local environment, report the exact steps and evidence. No fix yet.
   - Investigate and plan: find the root cause in the code and write a plan with the exact change; no code edits.
   - Fix it: find the root cause, make the smallest fix on a new branch named as the repository instructions say, verify it, and stop before committing.
   - Just open a session: load the issue and summarize it in a few lines, then wait for my instructions.
   Later and Ignore build no prompt.
2. Optional user note: `build_prompt` takes `note: Option<&str>` appended under "Note from me:".
3. Prompt files, in `src/services/terminal.rs` before launching: write the prompt to `<data dir>/prompts/<short_id>-<unix>.md`, return the path; delete files older than 30 days on each write.
4. `src/services/terminal.rs`: a pure `launch_command(os, repo_path, prompt_file, claude_command) -> CommandSpec` (program + args) and the `Launcher` impl that spawns it:
   - macOS: `osascript` with `tell application "Terminal" to do script "cd <repo> && <claude> \"$(cat <file>)\""` then `activate`. Quote paths with single quotes and escape for AppleScript strings.
   - Linux: first of `x-terminal-emulator`, `gnome-terminal --`, `konsole -e`, `xterm -e` found on PATH, running `sh -c 'cd <repo> && <claude> "$(cat <file>)"; exec $SHELL'`.
   - Windows: `cmd /c start "" powershell -NoExit -Command "Set-Location '<repo>'; <claude> (Get-Content -Raw '<file>')"`.
   Missing repo folder returns an error before spawning.
5. `src/services/watcher.rs`: `Watcher` holding the boxed services, with `src/actions/take_issue_action.rs` for the action logic it calls. `apply_poll(result) -> PollOutcome` (reconcile, save state, notify the new ones, return pending count and last error); `apply_action(issue_id, action, edited_prompt, note) -> Result` (Later and Ignore update state; others need a mapped repo, write the prompt file, launch, mark handled; unmapped project returns a clear error and does not change state); `prompt_preview(issue_id, action) -> String` for the UI.
6. Manual check in the Terminal panel on macOS: a tiny test binary or `cargo test -- --ignored` case that opens Terminal in `/tmp` running `printf` of a two-line prompt file instead of `claude`, to confirm the AppleScript quoting and that newlines survive. Ask the user to confirm the window opened. Record as a fact.
7. Tests in `tests/prompts.rs`, `tests/terminal.rs` and `tests/watcher.rs`: prompt contains header, safety block and the right action block for each action, and no action block leaks into another; note appended; prompt file naming and cleanup; `launch_command` for each OS with paths containing spaces and single quotes; `Watcher` with the fakes from `src/testing.rs` for every branch in step 5.
8. `cargo test` and clippy in the Terminal panel; fix until clean.

## Done when

- Tests cover every action, every OS command shape and every `Watcher` branch.
- The user saw the macOS Terminal window open with the two-line prompt intact, recorded in `facts.md`.
- Clippy is clean.

## Review before ending

- Read each generated prompt once as Claude would and check it is clear and generic.
- Tick this part in README Status and rewrite README Handoff.
