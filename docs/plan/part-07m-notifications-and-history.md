# Part 7m: smarter notifications, history and sharing

## Goal

Five small features the advisor chose because they fit how the user works (D64): a notification leads straight to its issue, says why it matters and stays silent when asked; the user sees what they already started for an issue; and can share one in a line. The last feature part before the full test.

## Read first

- `README.md` (Rules, Decisions D5, D7, D54, D55, D61 to D64, the Handoff blocks of parts 7i to 7l).
- `src/services/{notifier,watcher}.rs`, `src/actions/reconcile_assignments.rs`, `src/config/settings.rs`, `src/models/issue.rs`, `src/ui/windows/{issues,settings}.rs`, `src/ui/tray.rs`.
- `facts.md`: F08, F16, F18, F706 (notifications on macOS); `tests/{reconcile,notifier,watcher,settings}.rs`.

## Known facts

Checked on 2026-12-23 at `b7b56e4`.

- One notification per check already covers all new issues of that check. Clicking it does nothing today: `DesktopNotifier` drops the handle of `show()`.
- `notify-rust` 4.19.0 lists `wait_for_action` as supported on macOS with the backend Bugbell uses, on Windows and on Linux. It blocks its thread until the notification is answered or closed.
- `reconcile` notifies a new issue and a snoozed one whose time is up. An issue that was resolved and comes back is notified as if it were new, because Bugbell forgot it.
- Sentry marks an unresolved issue with a `substatus`; its documentation describes New, Ongoing, Escalating (more events than forecast) and Regressed (resolved, then happened again) (https://docs.sentry.io/product/issues/states-triage/).
- D5: nothing may interrupt the user. No window ever opens by itself.

## Steps

1. Click to open: a click on a notification opens the Issue window on that issue, or on New when it covers several. Waiting for the click must not block the app, keep it from quitting or pile up threads: only the newest notification needs to be clickable. If the issue is gone by then, open New and say so.
2. Why it matters: read `substatus` (optional) for the user's own issues. A notification says "Came back" for a regressed issue and "Getting worse" for an escalating one, and names the priority when it is high. A known issue that turns regressed or escalating is notified once per change, also when its badge is Opened or Seen, and then counts as New. Ignored issues never notify, and snoozed ones wait for their time. The first check still notifies nothing (D7), and so does the first check after the update. Show the same two words as a mark on the row and in the header.
3. Settings, in Checking: "Also notify when an issue comes back or gets worse" (on), and "Quiet hours" with from and to (off, 20:00 to 09:00 when switched on, local time, also over midnight).
4. Quiet hours: Bugbell keeps checking and counting, but shows no notification. At the end one notification sums up what came in, if it is still New. The tray menu's status line says "Quiet until 09:00".
5. History: remember for each issue when Claude was started, with which template and in which app (terminal or Claude Desktop), the last 20 per issue, without the prompt text. Show "Fix it, 2 days ago, terminal" under the header, with the rest folded. It survives when the issue leaves the list and comes back. Entries older than 180 days are dropped. An old `state.json` must load, and the MCP process must keep the history when it writes.
6. Copy summary: a button in the header that copies a short text for a teammate: short id, title, project, priority, events and users, first and last seen, assignee, link. No data about affected users.
7. Tests with a fixed clock and fakes: each notification reason and that it comes once, ignored and snoozed issues, the first check after the update, quiet hours over midnight and on a clock change, the summary, history limits, old files, two processes writing, and the copied text. Window images of the changed parts in light and dark mode. Update `README.md`, `CHANGELOG.md` and the website.
8. Commit as `feat:[#24] <summary>` on branch `part-9`, push, and get CI green with both Mac builds. No hands-on check here (D52): add the new checks to the 14-step list in the `Part 9:` Handoff block, the click on a notification first, because no test can prove it. Record facts F7m01 onward.

## Done when

- CI is green at the head commit, with both Mac builds, and the images look right in light and dark mode.
- Every rule in steps 2 to 5 has a test.
- With both new settings off, Bugbell notifies exactly as before this part.

## Review before ending

- Read the notification rules in step 2 against `reconcile` once more, with "could this ring twice?" in mind.
- Tidy the 14-step list in the `Part 9:` block, since four parts added to it: group it by window, drop what CI proves, and keep it as short as it can be.
- Tick this part in README Status and add your `Part 7m:` block to Handoff.
