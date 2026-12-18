# Part 5: UI and tray

## Goal

Replace the spike with the real app: Slint Settings and Issue windows, the tray menu, the poll thread, notifications and the keychain adapter, all wired to the `Watcher` service. The MCP mode comes in part 6, packaging in part 7.

## Read first

- `README.md` (Rules, Architecture, Decisions D4, D5, D8, D10).
- `facts.md` (part 1 tray, event loop and notification facts are essential here).
- `AGENTS.md`, `src/main.rs` (spike), `resources/ui/app.slint`, `src/services/watcher.rs`, `src/lib.rs`.

## Known facts

- Tray, event loop and notification behavior on macOS: `facts.md` entries from part 1.
- `Watcher` API: part 4 (`src/services/watcher.rs`).

## Steps

1. `src/services/keychain.rs`: `Keychain` implementing `SecretStore` over `keyring` (service `bugbell`, account `sentry-token`). `src/services/notifier.rs`: `DesktopNotifier`, one notification per poll: "1 new Sentry issue: <short id> <title>" or "<n> new Sentry issues".
2. Slint files in `resources/ui/` (`app.slint` importing `settings.slint` and `issues.slint`), using the std widgets, with their Rust glue in `src/ui/handlers/settings.rs` and `src/ui/handlers/issues.rs`:
   - SettingsWindow: Sentry base URL, org slug, token (password field; shows "saved" when a token exists and is only written when changed; a Remove token button), poll minutes, snooze minutes, Claude command, start at login checkbox (wired in part 7), project mapping text box (`sentry_project = /path` per line), Save, Test connection (runs one fetch and shows the count or the error), Cancel.
   - IssueWindow: list of pending issues (short id, title, project); details of the selected one; action choice (Verify it's real, Reproduce locally, Investigate and plan, Fix it, Just open a session); an editable prompt text area refreshed from `prompt_preview` when the action changes; an optional note field; buttons Start in terminal, Copy prompt (`arboard`), Open in Sentry (opens the permalink with the OS opener), Later, Ignore. A status line shows errors such as "No repo folder mapped for project web-backend".
2b. Tray icon (D25): the SVGs are in `resources/icons/` (part 8b copied them; copy from `docs/plan/assets/` if not). Render the tray icon to PNG once at 18 px and 36 px (`qlmanage -t -s <size> -o <dir>` or another tool already on the machine; install nothing) and commit the PNGs, so CI needs no converter. Load the 36 px PNG with `include_bytes!` and the `image` crate, and set it as a template image on macOS so it follows light and dark menu bars. Replace the spike's generated circle.
3. `src/app.rs` `configure()` builds the real services and the `Watcher`; `src/main.rs` only dispatches (no argument: tray app; `mcp`: part 6). Start the Slint loop with no window; `src/ui/tray.rs` creates the tray (per part 1 facts) with menu: status line (disabled item: "Watching, 2 new" / "Paused" / last error), Review issues (opens IssueWindow), Check now, Pause or Resume, Settings, Quit. On macOS show the pending count as the tray title.
4. Poll thread in `src/jobs/check_assignments.rs`: a `std::thread` with an `mpsc` channel of commands (CheckNow, Pause, Resume, SettingsChanged, Quit), waiting with `recv_timeout(poll_minutes)`. It reads the token through `SecretStore`, calls `IssueSource`, and posts the result with `slint::invoke_from_event_loop`. Paused means no fetch at all. No token or no org slug means no fetch and a status of "Set up in Settings".
5. First launch with no token: open SettingsWindow once. Otherwise no window opens by itself (D5).
6. Snoozed issues come back on the next poll after `snooze_until`; make sure that poll happens within `snooze_minutes` plus one poll interval.
7. Build and run in the Terminal panel. With the user: enter the token themselves in Settings (never in chat), set org slug and mappings from README Base, Test connection, and confirm the pending list behaves (first run baselines, so the user may need to assign a test issue to themselves or temporarily clear `state.json` to see a notification). Record results as facts.
8. `cargo test` and clippy; fix until clean.

## Done when

- The spike code is gone; the app runs from the tray with Settings and Issue windows working.
- Test connection succeeds with the user's token, entered by the user.
- One full path worked: notification, Review issues, pick an action, edit prompt, Start in terminal opens Claude in the mapped repo.
- Clippy is clean and all tests pass.

## Review before ending

- Confirm no window opens without a click except the first-run Settings window.
- Confirm the token never shows in logs or stdout.
- Tick this part in README Status and rewrite README Handoff.
