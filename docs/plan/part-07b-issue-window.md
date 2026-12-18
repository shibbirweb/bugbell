# Part 7b: Issue window and Claude Desktop

## Goal

Three improvements the user asked for after trying the app (D37): open an issue in a new Claude Desktop session as well as in a terminal, a friendly empty state in the Issue window, and a New / All assigned switch so already-assigned issues can be acted on. Packaging stays with part 7.

## Read first

- `README.md` (Rules, Decisions D4, D6, D10, D33, D37).
- The `Part 4:`, `Part 5:` and `Part 7:` Handoff blocks.
- `src/services/terminal.rs`, `src/services/watcher.rs`, `src/actions/take_issue_action.rs`, `src/config/settings.rs`, `src/ui/handlers/issues.rs`, `src/ui/handlers/settings.rs`, `resources/ui/issues.slint`, `resources/ui/settings.slint`.

## Known facts

- Claude Desktop opens a new Claude Code session from the link `claude://code/new?q=<prompt>&folder=<path>`: every value URL-encoded, the prompt prefilled in the composer (the user sends it), Claude Desktop asks to confirm the folder, only the first `folder` is used, and `q` is cut at about 14,000 characters (`prompt` is an alias for `q`). Source: https://support.claude.com/en/articles/14729294-open-claude-desktop-with-a-link (read 2026-12-18). Community reports say Windows may add the folder to an open window instead of a new one (anthropics/claude-code#92260).
- On first run Bugbell records all already-assigned issues as handled without notifying (D7); the maintainer had 88 such issues on 2026-12-18, so the Issue window was empty.
- Part 7 runs at the same time and owns `ci.yml`, `scripts/`, `resources/macos/`, the icon set, the `[profile.release]` lines, `src/services/login_item.rs`, `src/actions/sync_login_item.rs` and the start-at-login lines in the Settings handler.

## Steps

1. Claude Desktop launcher: `src/services/claude_desktop.rs` with a pure `desktop_link(prompt, repo_path) -> String` (URL-encode both, `q` and `folder`; if the prompt is over 13,000 characters, shorten the issue details part and keep the safety block and the task) and a `Launcher`-style `open` that hands the link to the OS opener (`open` on macOS, `cmd /c start ""` on Windows, `xdg-open` on Linux). Tests for encoding (spaces, quotes, `&`, `#`, newlines, non-ASCII), the length rule, and the opener command per OS.
2. Setting `open_claude_in`: `terminal` (default) or `claude_desktop`, in `Settings` with `#[serde(default)]` so old `settings.json` files still load; a choice in the Settings window ("Open Claude in: Terminal / Claude Desktop").
3. Issue window buttons: "Start in terminal" and "Open in Claude Desktop" side by side; the one matching the setting is the primary button. Both mark the issue handled like today. `Watcher::apply_action` (or a new sibling) takes where to open; keep the existing behaviour for the terminal.
4. Empty state: when the current list is empty, hide the action area and show a short message, for example "No new issues. Bugbell will notify you when one is assigned to you." with a "Show all assigned" link that switches the view.
5. New / All assigned switch at the top of the left column: "New" is today's pending list; "All assigned" lists every issue still assigned to the user from `state.json` (pending, snoozed, handled and ignored), newest first, with a small status label. Any issue in either view can be acted on; acting on an ignored or handled one works the same way. Add `Watcher` or `AppState` methods with tests for the all-assigned list and its order.
6. README: mention the Claude Desktop option in the actions section and the Settings list, with the note that Claude Desktop shows the prompt for you to send and asks to confirm the folder. One CHANGELOG line under Unreleased.
7. Commit as `feat:[#13] <summary>` on `part-7b`, push, and get CI green (no local builds, D33). Then download the CI app build and, with the user, check: the Claude Desktop button opens a new session in the mapped folder with the prompt filled in; the empty state; the All assigned view lists the existing issues and an action works from it. Record results as facts F7b01 onward.

## Done when

- CI is green on `part-7b`, with tests for the link building, the setting's default and the all-assigned list.
- The user confirmed the Claude Desktop button, the empty state and the All assigned view on the CI-built app, or the facts say what failed.
- README and CHANGELOG mention the Claude Desktop option.

## Review before ending

- Re-read the link format against the help article once more.
- Tick this part in README Status and add your `Part 7b:` block to Handoff.
