# Part 7i: assignee, resolved issues and clearer badges

## Goal

The Issue window shows who each issue is assigned to and whether it is resolved in Sentry, lists everyone's issues and recently resolved ones, and filters by assignee (D54, D55). What Bugbell checks in the background and notifies about stays the same. The full test in part 9 waits for this part.

## Read first

- `README.md` (Rules, Decisions D4, D5, D42, D45, D52 to D55, the `Part 7h:` and `Part 9:` Handoff blocks).
- `src/services/sentry.rs`, `src/models/issue.rs`, `src/actions/reconcile_assignments.rs`, `src/actions/page_issue_list.rs`, `src/services/watcher.rs`, `src/jobs/check_assignments.rs`.
- `src/ui/windows/issues.rs`, `sidebar.rs`, `badge.rs`; `src/console/mcp.rs`; `tests/issue_window.rs`, `tests/window_images.rs`.

## Known facts

Checked on 2026-12-23 at `b7b56e4`.

- The only request today is `is:unresolved assigned:me`, 90 days, up to 5 pages of 100. `reconcile` forgets an issue that is missing from it, so a resolved or reassigned issue disappears at the next check.
- "Handled" is Bugbell's own word. `AppState::mark` sets it when Claude was opened for an issue, and `baseline` sets it for every issue that was there at the first check. In `state.json` the two look the same.
- Sentry's issue JSON has `status` and `assignedTo` (`type` user or team, `id`, `name`, `email`); `assignedTo` is null for an unassigned issue. Bugbell reads neither yet. `firstSeen` and `lastSeen` are read into `Issue`, but not kept in `IssueRecord`; events and users are already in the header.
- Sentry's documentation lists `is:resolved`, `is:unassigned` and `assigned:me`, a repeatable `project` parameter that takes slugs, `limit` up to 100, `cursor`, and the sort orders `date` and `new` (https://docs.sentry.io/api/events/list-an-organizations-issues/). A sort by resolved date is not documented.

## Steps

1. Read `status` and `assignedTo` in the Sentry client, both optional, and keep `first_seen` and `last_seen` on the user's own records too. Keep the assignee as a type, an id and a display name. Fall back from name to email, and to "Unassigned" when there is none. Keep both on the user's own records in `state.json`; an old file without them must load.
2. Badges: Bugbell's own status becomes New, Snoozed, Ignored, Opened (Claude was opened for it) or Seen (it was there at the first check). New first checks record Seen. For an existing `state.json`, show "handled" records from the first check as Seen where `first_seen_by_app` tells them apart, and the others as Opened; say in Handoff what cannot be told apart. The MCP tools keep accepting `handled`.
3. A second kind of request, only for the window: one page at a time, on a background thread, for Everyone (`is:unresolved`, limited to the projects mapped in Settings) and Resolved (`is:resolved assigned:me`, 90 days). GET only. It runs when the view is opened, on Show more and on a refresh, never on the background check. `fetch_assigned`, `reconcile` and the notifications do not change.
4. Views in the Issue window: New, Mine (today's All assigned), Everyone and Resolved. Everyone includes unassigned issues, marked Unassigned. With no mapped projects it says so and points to Settings. Issues per load is the page size in every view. Show loading, empty and error states. An answer that arrives after the user changed view is dropped.
5. Each row shows the assignee's name. The header shows "Assigned to <name>" and the Sentry status, Unresolved or Resolved, next to Bugbell's own badge, so the two cannot be confused. It also shows how often the issue happened (events), how many users it hit, first seen and last seen. Show the times as short relative text ("3 hours ago", "12 days ago") in the user's own time zone, with the full date and time in a tooltip. Each row shows the event count and last seen, as long as the row stays easy to read.
6. Assignee filter in Everyone: Anyone, Me, Unassigned, then the people and teams by name. Filter in the Sentry request, not only in the loaded rows, so that paging stays right. Get the names from the loaded issues. Use Sentry's member list only if the token's present scopes allow it; never ask the user for a wider token. Record which of the two it is.
   Project filter in every view (D60): All projects, then the projects by name. In New and Mine the names come from the user's own issues and the filter works on the saved records; in Everyone and Resolved it goes into the Sentry request, so that paging stays right (Everyone offers the mapped projects). It works together with the assignee filter. The choice stays while the window is open and carries over between views where that project exists. The count in the menu bar and the notifications ignore it. An empty result says which filter is on and offers to clear it.
7. Actions: the start buttons, Copy prompt and Open in Sentry work in every view. Later and Ignore only on the user's own unresolved issues, because they steer notifications. Opening Claude for someone else's issue shows Opened on it later, stored apart from the records `reconcile` manages, so it can never cause a notification or a count.
8. Other people's names and issues stay in memory. They are not written to `state.json` (only the ids needed for step 7), logged or added to the MCP answers. Tests and images use made-up names.
9. Tests: the two new requests and their paging, missing and odd `assignedTo` values, an old `state.json`, the badges, the relative times (with a fixed `now`), missing dates, each view, both filters alone and together, a late answer, an error, and that Everyone and Resolved change neither the count nor the notifications. Add window images of Everyone and Resolved. Update `README.md`, its Issue window screenshots, `CHANGELOG.md` and the website where they describe the old views or "Handled".
10. Commit as `feat:[#20] <summary>` on branch `part-9`, push, and get CI green with both Mac builds. Check the images in light and dark mode. No hands-on check here (D52): add the new checks to the 14-step list in the `Part 9:` Handoff block. Record facts F7i01 onward.

## Done when

- CI is green at the head commit, with both Mac builds, and the images of all views look right in light and dark mode.
- Each view, the filter and the badges have tests, and the existing tests for polling and notifications pass unchanged, apart from the renamed status.
- The new hands-on checks are in the list for part 9.

## Review before ending

- Search the diff for anything that writes other people's names to disk or to the log.
- Confirm that every new request is a GET to the user's own Sentry URL.
- Tick this part in README Status and add your `Part 7i:` block to Handoff.
