# Part 6: MCP server mode and skill

## Goal

Let Claude Code use the app directly: the same binary run as `<binary> mcp` is a stdio MCP server over the app's own state, settings and keychain token, and a Claude Code skill in the app repo tells Claude how to use it. Claude can then ask what is new, read an issue, get the prompt for an action, and mark an issue later, ignored or handled, from whatever session the user is in. Packaging comes in part 7.

## Read first

- `README.md` (Rules, Architecture, File formats, Decisions D6, D11, D12).
- `facts.md`.
- `AGENTS.md`, `src/services/watcher.rs`, `src/models/issue.rs` (state load and save), `src/app.rs`, `src/main.rs`.

## Known facts

- Crate versions: `rmcp` 3.16.0, `tokio` 1.54.2, `schemars` 1.2.3 (`cargo search`, 2026-12-18).
- Unverified, to check in this part: the `rmcp` 3.x server API for a stdio transport and tool macros (read the crate README and examples in `~/.cargo/registry/src/*/rmcp-3.16.0/`); that `std::fs::File::lock` (stable since Rust 1.89) works for the cross-process lock on macOS.

## Steps

1. Read the `rmcp` 3.16.0 README and one stdio server example; record the server setup, tool macro and the Cargo features needed as facts. Add `rmcp`, `tokio` (only the features rmcp needs, current-thread runtime) and `schemars`.
2. Cross-process safety: the tray app and the MCP process both read and write `state.json`. Add a lock file next to it (`state.lock`) taken with `File::lock` around every load-modify-save, in `AppState::load` / `save` (a `with_state(dir, |state| ...)` helper in `src/models/issue.rs`). The tray app reloads state from disk before each change and before showing the Issue window. Add a test that two threads doing load-modify-save in a loop lose no update.
3. `src/main.rs`: if the first argument is `mcp`, run the console command in `src/console/mcp.rs`: the MCP server on stdio and never start Slint or the tray. Nothing else may print to stdout in this mode (stdout is the protocol); logs go to stderr.
4. `src/console/mcp.rs`, using the `Watcher` service and the same services from `src/app.rs`, with these tools (all names and descriptions generic):
   - `list_issues(status?: "pending" | "snoozed" | "all")`: short id, issue id, title, project, status, mapped repo path or "unmapped", permalink.
   - `get_issue(issue_id)`: all stored fields plus the mapped repo path.
   - `check_now()`: one fetch and reconcile (same rules as the app, including baselining), returns the issues that became pending. No desktop notification from this process.
   - `get_prompt(issue_id, action, note?)`: the exact prompt text from `build_prompt`, including the safety block (D6). `action` is one of verify, reproduce, plan, fix, open.
   - `set_status(issue_id, status: "later" | "ignore" | "handled")`.
   No tool opens a terminal, and no tool returns the token or the settings token state beyond "token set: yes or no".
5. Errors are returned as tool errors with the same short messages as the app (no token, 401, 404, unmapped project).
6. `resources/skill/SKILL.md` in the app repo (the skill Bugbell ships to its users, not a developer skill) (frontmatter `name` and `description` per the Claude Code skill format; read one existing skill such as split-plan-skill's `SKILL.md` for the format). It tells Claude: when the user asks about new or assigned Sentry issues, call `check_now` or `list_issues`, show a short table, ask which issue and which action, call `get_prompt`, then follow that prompt in the current session (including the safety check before any branch change or edit), and call `set_status handled` only when the user confirms the work started. Generic names only.
7. Tests in `tests/mcp.rs`: each tool with the fakes from `src/testing.rs` (call the handler functions directly, not over stdio), the stdout-clean rule (run the binary with `mcp`, send `initialize` and `tools/list` over stdin in a test, and parse every stdout line as JSON-RPC).
8. Manual check with the user: add the server to Claude Code with a copy of the binary in `dist/` so `cargo clean` does not remove it (`claude mcp add <name> -- <path to binary> mcp`, user scope or a scratch project, the user decides), run `list_issues` and `get_prompt` from a session, and confirm the tray app sees a `set_status` change after its next reload. Record results as facts. Do not edit any project's `.mcp.json` unless the user asks.
9. `cargo test` and clippy in the Terminal panel; fix until clean.

## Done when

- `<binary> mcp` answers `initialize` and `tools/list` with the five tools, and stdout carries only JSON-RPC.
- The concurrent state test passes.
- `resources/skill/SKILL.md` exists and the user ran at least `list_issues` and `get_prompt` from a Claude Code session.

## Review before ending

- Confirm no tool can open a terminal, edit Sentry, or reveal the token.
- Tick this part in README Status and rewrite README Handoff.
