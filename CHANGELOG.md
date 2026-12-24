# Changelog

All notable changes to Bugbell are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Add a line under `## [Unreleased]` with every user-visible change, in `### Features` or `### Fixes`. The Release workflow turns that section into the next version and uses it as the release notes.

## [Unreleased]

## [0.1.1] - 2026-12-24

### Fixes

- Windows no longer stay empty on Linux computers without a graphics card and with older drivers, such as virtual machines with Ubuntu 22.04. Bugbell draws with OpenGL there.
- Starting Bugbell a second time on Windows and Linux brings up the running one instead of a second copy.

## [0.1.0] - 2026-12-23

### Features

- Menu bar (tray) app for macOS with a native UI drawn with GPUI, no Dock icon and an optional start at login.
- Double-clickable `Bugbell.app` with its own icon, signed ad hoc; start at login adds it to the macOS Login Items (macOS 13 or later).
- Polls Sentry with your personal read-only token for unresolved issues assigned to you; the token lives only in the system keychain.
- Notifies once for each newly assigned issue and shows the number of pending issues in the menu bar. The first check only records the issues already assigned, without notifying.
- Issue window to pick what to do with an issue: verify it is real, reproduce it locally, investigate and plan, fix it, just open a session, later or ignore, with an editable prompt.
- Opens Claude Code in a new terminal window in the local repository mapped to the issue's Sentry project, with a Copy prompt fallback.
- Every prompt asks Claude Code to check `git status` and the current branch first, and to stop and ask before switching branches or editing over uncommitted work.
- Settings window for the Sentry address, organization, token, poll and snooze intervals, the Claude Code command and the project to repository mappings.
- `bugbell mcp` runs a stdio MCP server over the app's issues (list, get, check now, get a prompt, set a status), plus a Claude Code skill that uses it.
- Bugbell only reads from Sentry; it never resolves, assigns or edits anything there.
- Open in Claude Desktop: start a new Claude Code session in Claude Desktop with the prompt filled in, next to Start in terminal, with an Open Claude in setting for the main button; the Issue window also has a New and a Mine view, so issues assigned before the first check can be acted on, and a friendly message when a list is empty.
- Prompt templates: edit the five built-in prompts (with Reset to default) or add your own, using placeholders such as `{link}`, `{repo}` and `{note}` filled from the issue; the safety check is added unless a template turns it off. The editor lists every placeholder with its meaning and its value for a sample issue, click to copy, above a live preview. Every template is in the Issue window's Action list, and the MCP server gains `list_templates` and accepts template ids in `get_prompt`.
- The Issue window lists issues a page at a time, with a Show more button that says how many are left, and an Issues per load setting (5 to 100, default 10). Every check still reads all assigned issues from Sentry.
- The Settings window has titled sections in light and dark, the Test connection result with an icon and colour, a wrong project line named while you type, and the reason in red when Save is refused. Return saves, Escape closes, and Tab moves through every field.
- The Issue window shows each issue's level, events and affected users, a status badge in the Mine view, and a warning when its project has no repository folder. The arrow keys move through the list, Return in the note starts Claude Code, Escape closes, and an open window follows new checks without touching the prompt you are editing.
- The Prompt templates window marks each template as built in or custom, and shows the variables next to the live preview. Return in the name saves and Escape closes.
- The Issue window shows who an issue is assigned to, whether it is resolved in Sentry, how often it happened, and when it was first and last seen, with the full date and time in a tooltip.
- Two more views in the Issue window: Everyone lists all unresolved issues of your mapped projects, and Resolved lists your resolved issues of the last 90 days. Both are read from Sentry only when you open them, and never notify or count.
- Filters for every issue field that Sentry can search: project, assignee, priority, level, badge, first and last seen, events, users, environment, release, first release, error type, handled or unhandled, browser, system, category, URL, HTTP status and any other tag, with several values for one filter, and your organization's environments to pick from. They open in a panel beside the list, show as chips with a cross, and never change the count or the notifications. A typed value can never change the rest of the search.
- A search box for titles, messages and short ids, and a sort order for each view. Each view remembers its filters and its order, without other people's names or email addresses.
- When Sentry refuses a search the window says why and keeps the filters, and a rate limit says when to try again.
- Clearer badges: Opened means Claude was opened for the issue, Seen means it was already assigned at the first check. The MCP tool `set_status` still takes `handled`, and lists the issue as `opened`.
- The menu bar menu says how many new issues wait next to Review issues.
- Prompt templates can use the issue's latest event: `{stacktrace}`, `{exception}`, `{environment}`, `{release}`, `{tags}`, `{request}`, `{breadcrumbs}`, `{event_time}`, `{event_link}` and `{replay_link}`. It is loaded only for a template that uses it, stands in marked data blocks, and leaves out local variables, the affected user, cookies, headers, the request body and query strings.
- More variables from the issue itself: `{issue_id}`, `{priority}`, `{assignee}` and `{sentry_status}`. The variables panel groups them as Issue and Latest event.
- A refresh button for the issue on screen: it loads only that issue again, shows when, says when the issue was resolved or given to someone else, and keeps a prompt you edited.
- The Issue window shows Sentry's priority of an issue in its row and its header, and says when an issue is archived in Sentry.
- Open replay opens the session replay of the issue's latest event in the browser.
- A Details tab beside the prompt with everything Sentry's issue page shows, so you rarely need to open it: the events over time, the spread of the main tags, every exception with its stack trace, source lines and local variables, the breadcrumbs, the request, the affected user, all tags and contexts, the activity with comments and user feedback, suspect commits and the names of attachments. First, Older, Newer and Latest step through the events. It is read only, loaded when you open the tab, and kept in memory only: nothing of it goes into a prompt, a file or the MCP answers.
- A click on a notification opens the Issue window on that issue, or on the New view when it is about several.
- Notifications say why they came: "Came back" for an issue that was resolved and happened again, "Getting worse" for one that happens more often than expected, and a high priority. An issue you already know is notified once for each such change and counts as new again; ignored and snoozed issues stay silent. The same words mark the issue in the Issue window. A setting switches this off.
- Quiet hours: between two times of day Bugbell keeps checking and counting but shows no notification, then sums up in one what is still new. The menu bar menu says until when it is quiet.
- The Issue window shows when Claude was last started for an issue, with which template and in which app, with earlier starts folded behind it. The last 20 per issue are kept for 180 days.
- Copy summary copies a short text about an issue for a teammate, without data about the affected users.
- Windows and Linux (x86_64), as a preview: built, tested and started automatically, not yet used by hand. On Windows Bugbell is one `Bugbell.exe` in the notification area. On Linux it shows in the tray of desktops that support StatusNotifierItem, and runs in its window on those that do not.
