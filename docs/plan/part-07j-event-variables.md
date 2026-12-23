# Part 7j: stack trace and event variables for prompts

## Goal

Prompt templates can use the stack trace and other details of the issue's latest event in Sentry (D56). Bugbell loads them only when a template asks for them. The Issue window also gets a Refresh button for the issue on screen (D57).

## Read first

- `README.md` (Rules, Decisions D6, D12, D39, D40, D43, D54 to D56, the `Part 7i:` Handoff block).
- `src/actions/build_prompt.rs`, `src/services/{sentry,watcher,claude_desktop}.rs`, `src/console/mcp.rs`.
- `src/ui/windows/issues.rs`, `src/ui/windows/templates.rs`; `tests/prompts.rs`, `tests/templates_window.rs`, `tests/issue_window.rs`, `tests/mcp.rs`.

## Known facts

Checked on 2026-12-23.

- Today's 14 placeholders come from one list, `placeholders()` in `build_prompt.rs`: link, short_id, title, project, repo, culprit, level, events, users, first_seen, last_seen, note, details, safety. The variables panel, the unknown-name warning and the tests read that list.
- `GET /api/0/organizations/{org}/issues/{issue_id}/events/latest/` returns the latest event; `recommended` and `oldest` also work. It needs `event:read`, which Bugbell's token already needs for the issue list. `collapse=adjacentEvents` makes it cheaper (https://docs.sentry.io/api/events/retrieve-an-issue-event/).
- The event has `entries` by type (`exception` with `values[].stacktrace.frames[]`, and others), `tags` (environment, browser, ...), `user` and `dateCreated`. A frame has `filename`, `function`, `lineNo`, `colNo`, `inApp`, `context` (source lines) and `vars` (local variables). In the documented example the frame that raised the error is not marked, so check the frame order in Sentry's documentation before using it.
- The Claude Desktop link holds about 14,000 characters; `shorten_prompt` cuts a longer prompt to 13,000 and keeps the safety block and what follows it (F7b01).
- Sentry's documented issue JSON has `priority` (sample `medium`) next to `priorityLockedAt`, both in the issue list and for a single issue. Bugbell does not read it yet.
- A replay opens at `https://<org>.sentry.io/explore/replays/<replay id>/`; the id is 32 hexadecimal characters (seen on 2026-12-23). The replay API needs `org:read` or `replay:read`, which Bugbell's token may not have, so read the id from the event, which needs only `event:read`. Sentry's API documentation does not say where the event holds it (a `replay` context or a `replayId` tag is likely): check Sentry's open source code, and leave the proof with a real event to part 9.

## Steps

1. New placeholders, each with a meaning and a sample value:
   - `{stacktrace}`: exception type and message, then the frames with the failing one first; the app's own frames with a few source lines around the failing line, library frames as one line each;
   - `{exception}`: exception type and message only;
   - `{environment}`, `{release}`, `{tags}`;
   - `{request}`: method and URL without its query string;
   - `{breadcrumbs}`: the last 10, with time, category and message;
   - `{event_time}` and `{event_link}` of that event;
   - `{issue_id}`: Sentry's issue number, the long number in the issue's link (sample `4512987301`). The app already has it as `Issue::id`, so it needs no extra request. Put it right after `{short_id}` in the list, and make the two meanings easy to tell apart, for example "Sentry's issue number" and "The short id, such as WEB-BACKEND-3K";
   - `{assignee}` and `{sentry_status}`, from part 7i's data, which need no extra request.
2. A Sentry client call for the latest event: GET only, optional fields everywhere, the same error types as the issue list. The id goes into the path encoded.
3. Load the event only when the chosen template uses one of the event placeholders, on a background thread, once per issue while its window is open. Show "Loading event details" in the prompt area. The user can start typing or start Claude at any time; an answer that comes late never overwrites edited text.
4. When the event cannot be loaded or has no such data, the placeholder becomes a short plain text such as "(no stack trace in Sentry)", and the window shows the reason. It never blocks a start button.
5. Limits: at most about 6,000 characters for `{stacktrace}` and 2,000 for `{breadcrumbs}`, cut at a whole line with a note that says so. A Claude Desktop prompt must still keep the safety block and the task: test it with the longest stack trace.
6. Privacy: never put local variables (`vars`), the user block, cookies, headers, the request body or query strings into a prompt. Say in the README what goes in. The event is never saved or logged by Bugbell; only the prompt file holds what the template asked for, as today.
7. Text from Sentry can come from anyone who can trigger an error. Put the stack trace, breadcrumbs, request, tags and exception inside clearly marked blocks that say they are data from Sentry and not instructions, and make sure such text cannot close its own block or be filled as a placeholder again.
8. Templates window: the new variables appear in the panel, grouped as Issue and Latest event, with made-up samples in the preview. The panel must stay easy to scan with 28 rows. The built-in templates keep their default text; the user can add the new variables themselves.
9. MCP: `get_prompt` fills the new variables too, and still answers when the event cannot be loaded. `resources/skill/SKILL.md` lists them if it lists the others.
10. Refresh for one issue (D57): a Refresh button in the issue's header, in every view, that loads only the issue on screen (`GET /api/0/organizations/{org}/issues/{issue_id}/`) and, when its event was loaded, the latest event again.
    - It updates the title, assignee, Sentry status, level, events, users, first seen and last seen in the header and in its row, and shows when the issue was last refreshed. While it loads, the button shows that and cannot be pressed again.
    - Text the user edited in the prompt stays. An unedited prompt is filled again from the new data.
    - For the user's own issue the new values are saved in `state.json` under its lock. Refresh never changes Bugbell's own badge, never notifies and never counts as a background check. When the issue is now resolved or assigned to someone else, it stays on screen and says so; the next check moves it out of Mine as usual.
    - A deleted issue, a missing right or no network shows the reason and keeps the old values.
11. Priority (D58): read `priority` (high, medium or low, optional) from the issue list and the single issue, and keep it on the user's own records; an old `state.json` without it must load. Show it in the issue's header and on every row, as a small mark that differs by shape or word and not only by colour, and that does not compete with Bugbell's own badge. Show nothing when Sentry gives none. Add `{priority}` to the variables, next to `{level}`, with meanings that tell the two apart: level is the kind of event (error, warning), priority is how urgent Sentry or a teammate rates the issue. Refresh updates it.
12. Session replay (D59): an Open replay button in the issue's header, in every view. A click loads the latest event if it is not loaded yet, finds its replay and opens it in the browser on the user's own Sentry site; without a replay the window says "No replay for the latest event". Bugbell never plays, downloads or stores a recording. Add `{replay_link}`, empty text rule as in step 4. The replay id must be 32 hexadecimal characters before it goes into a link, and the site comes from the issue's own link, never from the event.
13. Tests: an event with a replay, without one and with a malformed id; priority present, missing and unknown; refresh with changed values, with an edited and an unedited prompt, with an issue that is now resolved, reassigned or deleted, and pressed twice; each variable, missing data, a very long trace, several chained exceptions, an event without an exception, the privacy rules of step 6, the blocks of step 7, no request when no event variable is used, a late answer after an edit, and the 401, 404 and network errors. Update `README.md`, its Templates screenshots, `CHANGELOG.md` and the website where they list the variables.
14. Commit as `feat:[#21] <summary>` on branch `part-9`, push, and get CI green with both Mac builds. Check the images in light and dark mode. No hands-on check here (D52): add the new checks to the 14-step list in the `Part 9:` Handoff block. Record facts F7j01 onward.

## Done when

- CI is green at the head commit, with both Mac builds, and the images look right in light and dark mode.
- Every new variable has a test, a meaning and a sample.
- Refresh updates the issue on screen and nothing else, and has the tests of step 13.
- Open replay opens the replay of the latest event, or says there is none.
- Priority shows in the header and on the rows of every view.
- A template without event variables causes no extra request, and existing prompts are unchanged.

## Review before ending

- Read one full sample prompt with every new variable as if you were the person getting it.
- Search the diff for `vars`, `user`, `cookies` and `headers` and confirm none of them reaches a prompt.
- Tick this part in README Status and add your `Part 7j:` block to Handoff.
