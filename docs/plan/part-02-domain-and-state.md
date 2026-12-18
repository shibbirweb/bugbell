# Part 2: domain and state

## Goal

Move the package into the Laravel Rust style layout (README "Architecture", D18), then the pure core: the issue model and state file, settings, the Action enum, the service traits tests need, and `reconcile_assignments`, with tests. No HTTP, UI or OS calls; those come in parts 3 to 5.

## Read first

- `README.md` (Rules, Architecture, File formats, Decisions D4, D5, D7).
- `facts.md` entries from part 1 (edition, crate versions in use).
- `Cargo.toml`.

## Known facts

- The package exists with lib and bin targets (part 1).
- File formats for `settings.json` and `state.json`: README "File formats the app uses".

## Steps

1. Layout first (D18): set `[lib] name = "app"` in `Cargo.toml`; add `rustfmt.toml` (`max_width = 120`); move the spike UI to `resources/ui/app.slint` and point `build.rs` at it; create `src/lib.rs` declaring the modules in README "Architecture" (empty `mod.rs` files only where a module has a file yet); write `AGENTS.md` (layout table and style rules from README "Architecture", plus the README list "Common rules for the app's AGENTS.md" copied as its "Rules" section, D19) and `CLAUDE.md` containing only `@AGENTS.md`. The spike `main.rs` must still compile.
2. `src/models/issue.rs`: `Issue` (id, short_id, title, culprit, project, permalink, level, count, user_count, first_seen, last_seen; strings and `Option`s), `IssueStatus` (Pending, Snoozed, Ignored, Handled), `IssueRecord` and `AppState` in one file, ordered model first. `src/support/action.rs`: `Action` (VerifyReal, ReproduceLocally, InvestigatePlan, Fix, OpenSession, Later, Ignore, with `label()`); `src/support/errors.rs`: the app's error enum. `src/config/settings.rs`: `Settings` (with `Default`) and `ProjectMapping`. Serde derives match the README formats exactly.
3. Service traits, each in its service's file with the real type added in a later part (D18: traits only where a test needs a fake): `IssueSource` in `src/services/sentry.rs` (`fetch_assigned(&self, settings, token) -> Result<Vec<Issue>, AppError>`), `SecretStore` in `src/services/keychain.rs` (get, set, delete token), `Notifier` in `src/services/notifier.rs` (`notify_new(&self, issues)`), `Launcher` in `src/services/terminal.rs` (`open(&self, repo_path, prompt_file, claude_command)`). No trait for time: functions take `now: i64`. Settings and state are concrete types with a folder argument, no trait. Error types with `thiserror` only if part 1 added it; otherwise plain enums implementing `Display`.
4. `src/actions/reconcile_assignments.rs`: `reconcile(state, fetched, now, snooze_minutes) -> ReconcileOutcome { state, to_notify }`. Rules:
   - First call with `baselined == false`: record every fetched issue as `handled`, set `baselined = true`, notify nothing (D7).
   - New id: add as `pending`, notify.
   - `snoozed` with `snooze_until <= now`: back to `pending`, notify again.
   - `ignored`, `handled`, `pending`: no notification.
   - Id in state but not fetched (unassigned or resolved): remove it, so a later reassignment notifies again.
   - Update title and permalink of known issues from the fetch.
   - Only called after a successful fetch; a failed fetch never changes state.
5. In `src/models/issue.rs` as `AppState` methods: `mark(state, issue_id, action, now, snooze_minutes)`: Later sets `snoozed` and `snooze_until`; Ignore sets `ignored`; any launch action sets `handled`. `pending_issues(state)` sorted by first_seen_by_app.
6. Load and save: `Settings::load(dir)` / `save(dir)` in `src/config/settings.rs` and `AppState::load(dir)` / `save(dir)` in `src/models/issue.rs`, each taking a folder (so tests use a temp dir). Missing file returns defaults; corrupt file returns an error and is not overwritten silently. Write atomically (temp file then rename). `src/config/paths.rs` resolves the real folders with `directories::ProjectDirs` per README; record the macOS path as a fact.
7. In `src/config/settings.rs`: parse helper for the Settings mapping text box used in part 5: one `sentry_project = /path` per line, blank lines and `#` comments ignored, errors name the line number. Plus the reverse formatter.
8. Tests, one file per feature (`tests/reconcile.rs`, `tests/issue_state.rs`, `tests/settings.rs`), importing `app::...`, with shared setup and fakes in `src/testing.rs` (tempdir via `std::env::temp_dir()` plus a unique subfolder, or the `tempfile` dev dependency): every reconcile rule above, mark and pending ordering, store round trips, missing and corrupt files, mapping parse and format with errors.
9. `cargo test` and `cargo clippy --all-targets -- -D warnings` in the Terminal panel; fix until clean. The spike `main.rs` may stay as is but must still compile.

## Done when

- `cargo test` passes and covers every reconcile rule in step 3 with its own test.
- Clippy is clean.
- `facts.md` has the macOS config and data dir paths.
- The folders match README "Architecture", and `AGENTS.md` and `CLAUDE.md` exist.

## Review before ending

- Re-read `reconcile` against the rules in step 3 line by line.
- Confirm no real org, project or path is in tests or fixtures.
- Tick this part in README Status and rewrite README Handoff.
