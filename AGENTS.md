# AGENTS.md

Guidance for coding agents (and people) working in this repository. `CLAUDE.md` imports this file, so Claude Code
and other agents read the same rules.

Bugbell is a cross-platform menu bar (tray) app in Rust with a native GPUI UI (through GPUI Kit). It polls Sentry with the user's
personal read-only token for unresolved issues assigned to them, notifies, lets the user pick an action with an
editable prompt, and opens Claude Code in a terminal in the mapped local repo. The same binary run as `bugbell mcp`
is a stdio MCP server over the app's state. Bugbell only reads from Sentry; it never resolves, assigns or edits
anything there.

## Commands

```bash
cargo build                                   # debug build
cargo test                                    # all tests
cargo test --test reconcile                   # one test file
cargo test --test window_images               # renders the windows to PNG files in target/window-images
cargo fmt --check                             # formatting
cargo clippy --all-targets -- -D warnings     # lints, must be clean
cargo clean                                   # run when a build session ends, to save disk space
```

## Layout

The folders follow the Laravel Rust starter's layout and style (without using the framework).

| Path | What lives there |
|---|---|
| `Cargo.toml` | `[lib] name = "app"`, so tests import `app::...` |
| `rustfmt.toml` | `max_width = 120` |
| `.github/workflows/` | `ci.yml` (tests and builds on macOS, Linux and Windows, window images, smoke tests), `release.yml` (the only way to release), `pages.yml` (the website) |
| `.github/scripts/` | `changelog-section.sh`: checks `CHANGELOG.md` and cuts the release notes. `smoke-*`: start the built app on Linux and Windows |
| `resources/icons/` | tray and app icons |
| `resources/readme/` | README pictures: window images made by `tests/window_images.rs`, the diagram, the menu bar |
| `resources/skill/SKILL.md` | the Claude Code skill shipped to users (uses the MCP tools) |
| `resources/macos/Info.plist` | bundle template |
| `resources/linux/`, `resources/windows/` | the desktop file and `INSTALL.txt`, and the icon of the `.exe` |
| `build.rs` | puts the icon and the version into the `.exe`; does nothing on other systems |
| `scripts/` | `bundle-macos.sh` builds the macOS `.app`, `package-linux.sh` and `package-windows.sh` the files for those systems |
| `src/main.rs` | dispatch only: no argument runs the tray app, `mcp` runs `console/mcp.rs` |
| `src/app.rs` | `configure()`: builds the services and the Watcher and wires them (composition root) |
| `src/lib.rs` | declares the modules |
| `src/config/` | `settings.rs` (Settings, ProjectMapping, load and save, mapping parser), `quiet_hours.rs` (QuietHours, TimeOfDay), `templates.rs` (prompt templates), `paths.rs` (app folders) |
| `src/models/` | `issue.rs`: Issue, IssueStatus, IssueRecord, AppState and the state file load and save. `event.rs`: an issue's latest event, in memory only. `event_details.rs`, `issue_details.rs`: everything the Details tab shows, which must never reach a prompt, a file or the MCP server. `history.rs`: when Claude was started for an issue |
| `src/actions/` | domain operations, pure where possible (`reconcile_assignments.rs`, `build_prompt.rs`, ...) |
| `src/services/` | `sentry.rs`, `sentry_event.rs` (reads the event JSON), `sentry_details.rs` and `sentry_details_json.rs` (the Details tab only), `keychain.rs`, `notifier.rs` and `mac_notification.rs` (notifications and the clicks on them), `terminal.rs`, `claude_desktop.rs`, `login_item.rs`, `opener.rs` (each with its trait when tests need a fake), `watcher.rs` |
| `src/jobs/` | `check_assignments.rs`: the poll thread |
| `src/console/` | `mcp.rs`: the stdio MCP server command |
| `src/ui/` | GPUI code only: `mod.rs` (event loop, `UiContext`), `tray.rs`, `theme.rs`, `windows/` (one file per window, and the parts they share) |
| `src/support/` | `action.rs` (Action enum), `errors.rs` (AppError), `json_file.rs` (JSON file read and atomic write) |
| `src/testing.rs` | shared test setup and fakes |
| `tests/` | one file per feature (`reconcile.rs`, `issue_state.rs`, `settings.rs`, ...) |
| `website/` | the landing page (Next.js, built and published by `pages.yml`; the app never uses it) |
| `dist/` | kept build outputs (git-ignored) |

There is no web server or database. Runtime files (`settings.json`, `templates.json`, `state.json`, prompt files) live in the system
app data folder from `directories::ProjectDirs::from("io.github", "shibbirweb", "bugbell")`. The Sentry token lives
only in the system keychain (service `bugbell`, account `sentry-token`).

## Style

- Domain nouns for types, verbs for functions; `is_` and `has_` for predicates.
- High-level functions first, private helpers below them.
- No catch-all `helpers`, `common` or `utils` modules.
- Concrete types and visible control flow. A trait only where a test needs a fake.
- A model's enums live in the model's file.
- Split a module by responsibility, not by line count.
- Comments almost never, only for a non-obvious why.
- No documentation files beyond README, CHANGELOG, AGENTS, CLAUDE, `LICENSE.md`, `THIRD_PARTY_NOTICES.md` and the build
  plan in `docs/plan/`.
- `cargo fmt` clean and `cargo clippy --all-targets -- -D warnings` clean.
- Functions that need the time take `now: i64` (unix seconds) instead of reading the clock.

## Rules

Git and pull requests
- Commit messages: `feat: <summary>` for features, `fix: <summary>` for fixes, one line. With a GitHub issue:
  `feat:[#12] <summary>` (no space before the bracket).
- No Co-Authored-By lines and no AI or tool credit in commits, pull requests, docs or code.
- Agents never stage, commit, push, tag or publish a release without the maintainer's go-ahead in chat. The
  maintainer pushes.
- Pull request test plans are plain bullet points, no checkboxes.
- Never the em-dash character anywhere (code, commits, PR text, docs). Use a comma, colon or period.
- Every user-visible change adds a line under `## [Unreleased]` in `CHANGELOG.md` (`### Features` or `### Fixes`);
  releases come only from the Release workflow in GitHub Actions, never by hand.

Working
- Plan first, check the plan, then change code. When something is ambiguous, ask before choosing; never implement a
  guess and mention it afterwards.
- Minimal, targeted changes: fix only what the root cause needs.
- Do numbered steps in order.
- Read the files next to a change before editing and follow their pattern.
- Search and read directly; no subagents.
- Fix dependency advisories by updating packages, never by removing them.
- Run long commands (builds, full test runs) where the maintainer can watch them, and run `cargo clean` when a build
  session ends to save disk space.
- Never print, log or commit a secret (tokens, keys). Tests use fake values.

Code
- `if` always with a full block, never a one-line form.
- Multi-line lists, struct literals and match arms: one item per line with a trailing comma (rustfmt does this).
- Name parameters and variables after the domain thing they hold (`issue_id`, not `id`).
- Default every value read from an external API so a missing key never errors (`#[serde(default)]`, `Option`,
  `unwrap_or_default`).
- A value used in one function stays a local variable, not a module constant.
- Logic lives in `actions/` and `services/`; UI handlers stay thin.
- Real tests for every action and service, in `tests/<feature>.rs`.
