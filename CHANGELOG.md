# Changelog

All notable changes to Bugbell are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Add a line under `## [Unreleased]` with every user-visible change, in `### Features` or `### Fixes`. The Release workflow turns that section into the next version and uses it as the release notes.

## [Unreleased]

### Features

- Menu bar (tray) app for macOS with a native Slint UI, no Dock icon and an optional start at login.
- Double-clickable `Bugbell.app` with its own icon, signed ad hoc; start at login adds it to the macOS Login Items (macOS 13 or later).
- Polls Sentry with your personal read-only token for unresolved issues assigned to you; the token lives only in the system keychain.
- Notifies once for each newly assigned issue and shows the number of pending issues in the menu bar. The first check only records the issues already assigned, without notifying.
- Issue window to pick what to do with an issue: verify it is real, reproduce it locally, investigate and plan, fix it, just open a session, later or ignore, with an editable prompt.
- Opens Claude Code in a new terminal window in the local repository mapped to the issue's Sentry project, with a Copy prompt fallback.
- Every prompt asks Claude Code to check `git status` and the current branch first, and to stop and ask before switching branches or editing over uncommitted work.
- Settings window for the Sentry address, organization, token, poll and snooze intervals, the Claude Code command and the project to repository mappings.
- `bugbell mcp` runs a stdio MCP server over the app's issues (list, get, check now, get a prompt, set a status), plus a Claude Code skill that uses it.
- Bugbell only reads from Sentry; it never resolves, assigns or edits anything there.
- Open in Claude Desktop: start a new Claude Code session in Claude Desktop with the prompt filled in, next to Start in terminal, with an Open Claude in setting for the main button; the Issue window also has a New and an All assigned view, so issues assigned before the first check can be acted on, and a friendly message when a list is empty.
- Prompt templates: edit the five built-in prompts (with Reset to default) or add your own, using placeholders such as `{link}`, `{repo}` and `{note}` filled from the issue; the safety check is added unless a template turns it off. The editor lists every placeholder with its meaning and its value for a sample issue, click to copy, above a live preview. Every template is in the Issue window's Action list, and the MCP server gains `list_templates` and accepts template ids in `get_prompt`.
- The Issue window lists issues a page at a time, with a Show more button that says how many are left, and an Issues per load setting (5 to 100, default 10). Every check still reads all assigned issues from Sentry.
- A polished macOS look: the native Cupertino style on macOS, light and dark, with a shared theme. Settings groups its fields into sections, shows the Test connection result with an icon and colour next to the button, names a wrong project line while you type and shows in red why Save stopped. The Issue window has a sidebar with short id, title, project and status, a New / All assigned switch, and a header with the issue's level, events and users and an Open in Sentry link. The Templates window shows built-in and custom templates in a sidebar, the preview in a frame and whole variable rows. Return runs a window's main button and Escape closes it. The menu bar menu shows how many issues are new next to Review issues.
