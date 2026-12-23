# Part 7k: full issue details in the Issue window

## Goal

The user can read everything about an issue inside Bugbell, without opening the Sentry site (D61). Read-only: changing an issue in Sentry is not part of this.

## Read first

- `README.md` (Rules, Decisions D2, D5, D12, D54 to D61, the `Part 7i:` and `Part 7j:` Handoff blocks).
- `src/services/sentry.rs` and the event model from part 7j, `src/ui/windows/issues.rs`, `sidebar.rs`, `badge.rs`, `src/ui/theme.rs`.
- `tests/issue_window.rs`, `tests/window_images.rs`, `tests/sentry.rs`.

## Known facts

Read on 2026-12-23 in https://docs.sentry.io/api/events/. Each of these is a GET that needs only `event:read`, which Bugbell's token already needs for the issue list, unless it says otherwise.

- `issues/{id}/`: status and its details, priority, first and last release, `activity`, `seenBy`, `participants`, `tags`, `stats`, `userReportCount`, `numComments`.
- `issues/{id}/events/{latest|oldest|recommended|<event id>}/`: `entries` (exception, breadcrumbs, request, and others), `tags`, `contexts`, `user`, `release`, `sdk`, `errors`, `previousEventID`, `nextEventID`.
- `issues/{id}/events/`: the list of events, with paging. `issues/{id}/tags/{key}/`: how the values of one tag are spread.
- Also documented, scopes not checked: an issue's comments, activity and user reports, and an event's attachments and suspect commits.
- Part 7j already loads the latest event, refreshes one issue and opens its replay.

## Steps

1. Two tabs in the right side of the Issue window: Prompt (today's form, still first) and Details. The header and the footer with the start buttons stay for both, so that Claude can be started from either. Switching tabs keeps an edited prompt. Remember the last tab while the window is open.
2. Details loads when it is opened, not before: the issue and its event side by side on background threads. Show each section as soon as its data is there. A section that fails says why and has a Try again; the others stay. An answer for an issue the user has left is dropped.
3. Sections, in this order, each foldable, and hidden when Sentry has nothing for it:
   - Error: every exception in the chain with type and message, and the stack trace; the app's own frames open with source lines, library frames folded, a Copy button;
   - Breadcrumbs: time, category, level and message, newest last;
   - Request: method, full URL, query, body and headers;
   - Affected user: id, name, email, IP address;
   - Tags and contexts: browser, system, device, environment, release and the rest as a table;
   - Local variables, inside the frame they belong to, folded.
4. Step through events: First, Older, Newer and Latest, with the event's time and id, and Copy for the id.
5. Overview: events over the last 24 hours and 30 days as a small bar chart, first and last seen with their releases, users affected, and the spread of the main tags (browser, system, environment, release).
6. Activity: who did what and when (assigned, resolved, regressed, priority changed), with the comments and user feedback in the same timeline. Attachments and suspect commits: list names, authors and messages if the present token may read them, no downloads.
7. What the token may not read is left out with one line that names it. Never ask for a wider token.
8. On screen everything is shown as Sentry sends it; Sentry has already removed what the project's own rules filter. It stays in memory for the open window only: never on disk, in the log, in the MCP answers or in a prompt. The prompt variables keep the privacy rules of part 7j.
9. All text from Sentry is shown as plain text: no links that open by themselves, no HTML, no images loaded from the web. A very long value is cut on screen with Show all. A stack trace with hundreds of frames or a body of a megabyte must not freeze the window.
10. Look: the same quiet style as the approved windows, monospace only for code, easy to scan, light and dark, usable at the smallest window size. Text can be selected and copied everywhere. Keyboard: a shortcut for each tab, and the arrow keys keep working in the list.
11. Tests with made-up data: each section with full, partial and missing data, odd types, very large values, one failed request beside a good one, stepping through events, fast switching between issues, an edited prompt kept across tabs, and that nothing of it is written to disk. Window images of Details in light and dark mode. Update `README.md`, one new screenshot, `CHANGELOG.md` and the website.
12. Commit as `feat:[#22] <summary>` on branch `part-9`, push, and get CI green with both Mac builds. No hands-on check here (D52): add the new checks to the 14-step list in the `Part 9:` Handoff block, with one of the user's real issues compared side by side with the Sentry site. Record size and facts F7k01 onward.

Clean stop point: after step 4 is committed and green, if the part gets too long for one session. Say so in Handoff; the advisor then starts a second session for steps 5 to 12.

## Done when

- CI is green at the head commit, with both Mac builds, and the images look right in light and dark mode.
- Every section of step 3, the overview, the activity and the event steps have tests.
- A test proves that the details are not written to disk.
- The Handoff block lists what Sentry's page shows and Bugbell does not.

## Review before ending

- Compare the sections with the fields listed in Sentry's documentation for an issue and an event.
- Search the diff for every place that writes a file or a log line.
- Tick this part in README Status and add your `Part 7k:` block to Handoff.
