# Part 7e: list paging

## Goal

The Issue window lists issues a page at a time instead of all at once: the first 10, then a "Show more" button that adds the next 10 (D42). The page size is a setting, "Issues per load", 5 to 100, default 10. The background check is not changed: it still reads every assigned issue from Sentry, so no new assignment is missed. Runs after part 7c is merged and before part 7d, so 7d polishes the new controls too.

## Read first

- `README.md` (Rules, File formats, Decisions D7, D37, D42).
- The `Part 7b:` and `Part 7c:` Handoff blocks.
- `src/config/settings.rs`, `resources/ui/settings.slint`, `src/ui/handlers/settings.rs`.
- `resources/ui/issues.slint`, `src/ui/handlers/issues.rs` (`reload`, `listed_issue`), `src/services/watcher.rs` (`pending_issues`, `assigned_issues`).

## Known facts

- `SentryClient::fetch_assigned` reads up to 5 pages of 100 per check; `reconcile` needs the whole list to tell new and removed assignments apart, so the fetch stays as it is (user, 2026-12-19).
- Both views (New and All assigned) are built from `state.json` by `WatcherService`, not fetched from Sentry when the window opens.
- The MCP `list_issues` tool is not part of this change: Claude still gets the whole list.

## Steps

1. Settings: add `issues_per_load: u32` with `#[serde(default)]` giving 10, so an older `settings.json` still loads; clamp to 5..=100 when saving and loading. Add it to the File formats example in `README.md`.
2. Settings window: an "Issues per load" number field near the check interval, with the same validation style as the other numbers.
3. Issue window: keep a shown count per view, starting at the setting. `reload` shows the first `shown` issues of the view; under the list, a "Show more (N left)" button adds one more page and hides itself when nothing is left. Switching view or reopening the window resets the count; reloading after an action keeps it, and the selected issue stays selected when it is still shown.
4. Keep the row index mapping in `listed_issue` right for the shown slice (selection, actions, Later, Ignore).
5. Tests: settings default and clamping, an older `settings.json` without the field, and the paging helper (first page, next page, last page shorter, empty list). Put the paging arithmetic in a small pure function so it is testable without Slint.
6. Commit as `feat:[#16] <summary>`, push, and get CI green (no local builds, D33). Run the Done when check on the CI-built app yourself (D44).

## Done when

- CI is green with the new tests.
- On the CI-built app, with more assigned issues than one page: All assigned shows one page, Show more adds the next, the count in the button is right, and changing the setting changes the page size.
- The background check and the MCP tools behave as before.

## Review before ending

- Confirm `fetch_assigned` and `reconcile` are untouched.
- Tick this part in README Status and add your `Part 7e:` block to Handoff.
