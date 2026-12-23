<p align="center">
  <img src="resources/icons/app-icon.svg" width="128" height="128" alt="Bugbell logo, a ladybug shaped like a bell">
</p>

<h1 align="center">Bugbell</h1>

<p align="center">Rings when a Sentry issue lands on you, then hands it to Claude Code.</p>

<p align="center"><a href="https://shibbirweb.github.io/bugbell/">Website</a></p>

<p align="center">
  <img src="resources/readme/menu-bar.svg" width="360" alt="The Bugbell icon with a count of 2 in a light and a dark menu bar">
</p>

Bugbell is a small menu bar (tray) app for Sentry users who work with [Claude Code](https://claude.com/claude-code).
It checks Sentry every few minutes for unresolved issues assigned to you. When a new one arrives it raises a
notification and a count in the menu bar. You pick what Claude should do, edit the prompt if you like, and Bugbell
opens Claude Code in a terminal in the right local repository. The same app also runs as an MCP server, so you can
ask Claude "anything new on Sentry for me?" from any session.

Bugbell only reads from Sentry. It never resolves, assigns or edits anything there, and it needs no Sentry
integration, webhook or admin rights: your own personal token is enough.

## How it looks

The bell sits in the menu bar and shows how many new issues wait for you (above). It follows the light and dark menu
bar, and the windows follow your system's light or dark mode. The issues in these pictures are made up.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="resources/readme/issues-dark.png">
    <img src="resources/readme/issues-light.png" width="800" alt="The Issue window: everyone's issues with their assignees on the left, and on the right the prompt for the selected one with the buttons that start Claude Code">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="resources/readme/templates-dark.png">
    <img src="resources/readme/templates-light.png" width="800" alt="The Prompt templates window: the template text, the variables it can use and a preview with a sample issue">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="resources/readme/settings-dark.png">
    <img src="resources/readme/settings-light.png" width="800" alt="The Settings window: Sentry, checking, Claude, projects and start at login">
  </picture>
</p>

## How it works

<p align="center">
  <a href="https://shibbirweb.github.io/bugbell/#architecture"><img src="resources/readme/architecture.svg" alt="Bugbell's poller fetches issues from Sentry, saves them, rings the menu bar; you pick an action and Bugbell opens Claude Code in your repo. A Claude session can also ask Bugbell through its MCP server."></a>
</p>

<p align="center"><a href="https://shibbirweb.github.io/bugbell/#architecture">Open the interactive diagram</a> and click a case
to play it step by step.</p>

1. Every few minutes Bugbell asks Sentry for the unresolved issues assigned to you.
2. A new issue is saved locally as pending and announced once: one notification and a count in the menu bar. No window
   opens by itself, so nothing interrupts your work.
3. When it suits you, click the notification or choose **Review issues** from the menu bar, then pick an action.
4. Bugbell writes the prompt to a file and opens Claude Code in a new terminal window, in the repository folder you
   mapped to that Sentry project. Or, if you prefer, it opens a new Claude Code session in Claude Desktop.

On the very first check Bugbell only records the issues already assigned to you, without notifying, so you do not get
a burst of alerts for old work. They are still within reach in the Issue window, which has four views:

| View | What it lists |
|---|---|
| **New** | The issues that wait for you, oldest first |
| **Mine** | Every unresolved issue assigned to you, newest first with its badge |
| **Everyone** | All unresolved issues of the projects mapped in Settings |
| **Resolved** | Issues assigned to you that are resolved in Sentry, from the last 90 days |

Each issue shows its priority in Sentry (an arrow up for high, a dash for medium, an arrow down for low), who it is
assigned to, whether it is resolved in Sentry, how often it happened, how many users it hit, and when it was first and
last seen. Bugbell's own badge next to it says what happened here: **New**, **Snoozed**,
**Ignored**, **Opened** (Claude was opened for it) or **Seen** (it was already assigned at the first check).

The views list a page at a time (the **Issues per load** setting, 10 by default), with a **Show more** button under the
list. Everyone and Resolved are read from Sentry only when you open them, refresh them or ask for more. They never
notify or count: every check still reads only the issues assigned to you, all of them.

The search box finds issues by title, message or short id. **Filter** opens a panel beside the list:

| Filters | Where |
|---|---|
| Project, priority, level, last seen, first seen, number of events | Every view |
| Environment, release, first release, error type, handled or unhandled, browser, system, category, URL, HTTP status, any other tag by name and value | Every view, answered by Sentry |
| Assigned to: you, unassigned, a person or a team | Everyone |
| Bugbell's badge | Mine |
| Number of users | New and Mine |

You can choose several values for one filter; an issue then matches with any of them. Values you type match exactly, so
a `*` is only a star. Bugbell offers the environments of your organization to pick from, when your token may read them,
and for the other filters the values it has seen in the issues and events loaded so far. The filters that are on stand
under the search box, each with a cross. New and Mine search only titles and short ids, because the message is not saved
on your Mac.

**Sort** orders the list by last seen, first seen, events or users, and in New and Mine also by priority.

Each view remembers its filters and its order in `settings.json` when you close the window, but no search text, no tag
about a person, and nobody else's name or email address. Filters only change what the window lists, never the count in
the menu bar or the notifications.

The refresh button above an issue asks Sentry for that one issue again, for example after a teammate changed it. It
keeps a prompt you edited, notifies nothing and does not count as a check. **Open replay** opens the session replay of
the issue's latest event in your browser, or says that it has none.

**Copy summary** copies a few lines for a teammate: short id, title, project, priority, events and users, first and
last seen, assignee and the link. It says how many users are affected, never who. Under the header Bugbell shows when
Claude was last started for the issue, with which template and where, such as "Fix it, 2 days ago, terminal"; earlier
starts are folded behind it. The last 20 per issue are kept for 180 days, also when the issue leaves your list and
comes back.

### Notifications

A click on a notification opens the Issue window on its issue, also when a filter hides it in the list, or on **New**
when it is about several. Your filters stay as they are. The notification says why it came:

| It says | When |
|---|---|
| **1 new Sentry issue** | An issue was assigned to you, or a snoozed one is due |
| **Came back** | Sentry calls the issue regressed: it was resolved and happened again |
| **Getting worse** | Sentry calls the issue escalating: it happens more often than expected |

A high priority is named too. An issue you know already is notified once for each such change and then counts as new
again, also when you had opened it. Ignored issues never notify, and snoozed ones wait for their time. The same words
mark the issue in the list and its header. To hear only about new and snoozed issues, switch off **Also notify when an
issue comes back or gets worse** in Settings.

In **quiet hours** Bugbell keeps checking and counting but shows no notification. When they end, one notification sums
up what came in and is still new.

### Issue details

The right side of the Issue window has two tabs: **Prompt**, where you start Claude, and **Details**, with what Sentry's
own page shows for the issue. Bugbell asks Sentry for it when you open the tab (Command-1 and Command-2 switch the tabs,
Control on Windows and Linux).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="resources/readme/details-dark.png">
    <img src="resources/readme/details-light.png" width="800" alt="The Details tab: the error with its stack trace, the source around the failing line, local variables and a library frame">
  </picture>
</p>

| Section | What it shows |
|---|---|
| **Overview** | Events over the last 24 hours and 30 days, first and last seen with their releases, and how the events spread over browsers, systems, environments, releases and other tags |
| **Error** | Every exception of the chain with its stack trace. Your own code is open with its source lines, library frames are folded, and local variables unfold inside their frame |
| **Breadcrumbs** | The steps before the error, newest last |
| **Request** | Method, URL, query, body, headers and cookies |
| **Affected user** | Id, name, email and IP address |
| **Tags and contexts** | All tags, and the browser, system, device and other contexts |
| **Activity** | Who did what and when, with comments and user feedback |
| **Suspect commits**, **Attachments** | Authors and messages; names, types and sizes (nothing is downloaded) |

**First**, **Older**, **Newer** and **Latest** step through the issue's events. Click a headline to fold a section. All
text can be selected and copied, and it is only ever plain text: links in it do not open and images do not load.
A section that cannot be loaded says why and has a **Try again**, and what your token may not read is named in one line.

Details are read only, and they show what Sentry stored, so what your project's data scrubbing removed stays removed.

## Actions

| Action | What Claude is asked to do |
|---|---|
| Verify it's real | Decide whether it is a real bug, noise, a bot or already fixed. No code changes; ends with a short verdict |
| Reproduce locally | Find the steps and data that trigger it and reproduce it locally. No fix yet |
| Investigate and plan | Find the root cause and write a plan with the exact change. No edits |
| Fix it | Make the smallest fix on a new branch, verify it, and stop before committing |
| Just open a session | Load the issue, summarize it in a few lines and wait for you |
| Later | Snooze the issue; it comes back after the snooze time |
| Ignore | Hide the issue in Bugbell (nothing changes in Sentry) |

You can edit every prompt before it is sent and add a note. **Start in terminal** opens Claude Code in a new terminal
window. **Open in Claude Desktop** opens a new Claude Code session in Claude Desktop instead, with the
`claude://code/new` link: Claude Desktop shows the prompt in its composer for you to send, and asks you to confirm the
repository folder first. Prompts longer than the link allows are shortened in the issue details, never in the safety
check or the task. The **Open Claude in** setting picks which of the two buttons is the main one. **Copy prompt** puts
the prompt on the clipboard instead, and **Open in Sentry** opens the issue in your browser.

Every prompt carries the same safety check unless its template turns it off: Claude first looks at `git status` and
the current branch, and stops to ask you before switching branches or editing when there are uncommitted changes or
another task's branch is checked out. It also follows the repository's own CLAUDE.md or AGENTS.md, and never commits
or pushes unless you say so.

Prompts ask Claude to read the issue with its Sentry tools first, so Claude Code works best with Sentry's MCP server
added.

### Prompt templates

The prompts come from templates you can change in **Prompt templates...** (in the menu bar menu and in Settings). The
five actions above are built-in templates: edit them, and **Reset to default** brings back the text Bugbell shipped
with. **New template** makes your own, which you can rename, edit and delete. Every template shows up in the Issue
window's Action list, built-ins first, and works with Start in terminal, Open in Claude Desktop and Copy prompt. Later
and Ignore stay buttons.

A template is plain text with placeholders that Bugbell fills from the issue. A value Sentry did not send is left
empty, and a name in braces that is not a placeholder is sent as written (the editor lists it under the text). The
editor's variables panel lists every placeholder with what it means and its value for a sample issue; click one to
copy it. Next to it, the preview shows the whole prompt for that sample issue.

| Placeholder | Filled with |
|---|---|
| `{link}` | The issue's Sentry link |
| `{short_id}`, `{issue_id}` | The short id, such as `WEB-BACKEND-3K`, and Sentry's issue number, such as `4512987301` |
| `{title}`, `{project}` | The title and Sentry project |
| `{repo}` | The repository folder mapped to the project |
| `{culprit}` | Where the error happened |
| `{level}`, `{priority}` | The kind of event (error, warning), and how urgent Sentry or a teammate rates the issue (high, medium, low) |
| `{assignee}`, `{sentry_status}` | Who it is assigned to, and whether it is unresolved, resolved or archived in Sentry |
| `{events}`, `{users}` | How many events and affected users |
| `{first_seen}`, `{last_seen}` | When Sentry first and last saw it |
| `{note}` | Your note from the Issue window; without `{note}` the note is added at the end |
| `{details}` | The issue header the built-ins start with, leaving out lines Sentry sent no value for |
| `{safety}` | Where the safety check goes |

These come from the issue's latest event. Bugbell asks Sentry for it only when a template uses one of them. When
Sentry has no such data, or the event cannot be loaded, the prompt says so in a few words and you can still start:

| Placeholder | Filled with |
|---|---|
| `{stacktrace}` | The error, its causes and their frames, the failing one first, with a few source lines for your own code (up to about 6,000 characters) |
| `{exception}` | Only the type and message of the error and its causes |
| `{environment}`, `{release}` | Where the app ran and its release |
| `{tags}` | The event's tags, without those about the user |
| `{request}` | The method and address of the request, without its query string |
| `{breadcrumbs}` | The last 10 steps before the error, newest first (up to about 2,000 characters) |
| `{event_time}`, `{event_link}` | When the event happened and its Sentry link |
| `{replay_link}` | The link to its session replay |

Anyone who can trigger an error in your app can put text into these. The stack trace, exception, tags, request and
breadcrumbs therefore stand in marked blocks that tell Claude to read them as data and not as instructions, and no
text from Sentry can end its own block. Read a prompt before you send it all the same.

**Include safety check** is on for every new template: the check goes where the template has `{safety}`, or first when
it has none. Turn it off for a template that should send only your own words.

If you usually paste the Sentry link into Claude Code and let the Sentry MCP server read the issue, a template can be
just that:

```
{link}

Check this Sentry issue with the Sentry MCP, find the root cause in this repo, and tell me before you change anything.
```

Templates live in `templates.json` next to `settings.json`. If that file cannot be read, Bugbell shows the error and
uses the built-ins without changing the file.

## Install

Download the file for your computer from the
[latest GitHub release](https://github.com/shibbirweb/bugbell/releases/latest).

| Your computer | File |
|---|---|
| Mac with Apple Silicon | `Bugbell-0.1.0-macos-arm64.zip` |
| Mac with Intel | `Bugbell-0.1.0-macos-x86_64.zip` |
| Either Mac (a larger download) | `Bugbell-0.1.0-macos-universal.zip` |
| Windows, 64-bit (preview) | `Bugbell-0.1.0-windows-x86_64.zip` |
| Linux, 64-bit (preview) | `Bugbell-0.1.0-linux-x86_64.tar.gz` |

**Windows and Linux are a preview.** They are built, tested and started automatically for every change, but nobody has
used them by hand yet. Please [report](https://github.com/shibbirweb/bugbell/issues) what does not work. One thing is known: starting Bugbell a second
time there runs a second copy, and both notify you. Quit one from its tray menu.

Each file has a `.sha256` file next to it. To check a download, run `shasum -a 256 -c <file>.sha256` (on Linux
`sha256sum -c <file>.sha256`) in the folder that holds both.

### macOS

Unzip the file and move `Bugbell.app` to `Applications`. Bugbell is signed ad hoc, not notarized by Apple, so macOS
blocks the first open. Open it once and click **Done** in the warning, then go to **System Settings > Privacy &
Security**, click **Open Anyway** next to the Bugbell message and confirm with your password. macOS offers that button
for about an hour after you tried to open the app. Or remove the quarantine flag in a terminal:

```bash
xattr -dr com.apple.quarantine /Applications/Bugbell.app
```

Bugbell has no Dock icon; look for the bell in the menu bar.

### Windows

Unzip the file, put `Bugbell.exe` in a folder of its own and start it. It is not signed, so SmartScreen warns the first
time: click **More info**, then **Run anyway**. Bugbell runs in the notification area of the taskbar; Windows may keep
new icons behind the arrow there.

The Sentry token goes to the Windows Credential Manager. Claude Code opens in PowerShell in your default terminal. When
Claude Code is installed as a script instead of `claude.exe`, it gets the path of the prompt file to read instead of the
prompt itself, because Windows could run parts of the text as commands.

### Linux

Unpack the file and follow `INSTALL.txt` in it. Bugbell needs X11 or Wayland, a graphics driver with Vulkan or OpenGL,
and a Secret Service such as GNOME Keyring or KWallet for the token. It starts on systems as new as Ubuntu 22.04 or
Debian 12, but **on Ubuntu 22.04 its windows stayed black in our automatic test**, while they draw correctly on the
newest Ubuntu. Whether that also happens on a real computer with a graphics card is not known yet, so use a recent
system for now.

Its icon shows in the tray of KDE Plasma and of other desktops that support StatusNotifierItem. GNOME needs the
[AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/)
extension, which Ubuntu has already. Without a tray Bugbell opens its Issue window at start and runs until you close it;
minimize it to keep it checking.

### Build from source

You need [Rust](https://rustup.rs) (stable). On macOS the Xcode Command Line Tools are enough
(`xcode-select --install`); full Xcode is not needed.

```bash
git clone https://github.com/shibbirweb/bugbell.git
cd bugbell
cargo build --release
```

The binary is `target/release/bugbell`. Run it with no argument for the menu bar app.

## Set up

### Sentry token

Bugbell uses a personal Sentry token, so it sees exactly what you see. In Sentry, open **User settings > Personal
Tokens** (on sentry.io: `https://sentry.io/settings/account/api/auth-tokens/`) and create a token with read access
only:

| Scope | Access |
|---|---|
| Issue and Event | Read |
| Project | Read |
| Organization | Read |

Paste it into Bugbell's Settings. It is stored only in the system keychain (service `bugbell`, account
`sentry-token`), never in a file, and Bugbell never shows it again.

### Settings

Bugbell opens Settings on first launch. Later, choose **Settings...** from the menu bar. Return saves,
Escape closes without saving, and the reason a Save was refused shows in red next to the buttons.

| Field | Meaning |
|---|---|
| Sentry base URL | `https://sentry.io`, or your own Sentry server |
| Organization slug | The organization part of your Sentry URLs, for example `acme` |
| Token | Your personal token; shows "saved" once stored, with a button to remove it |
| Poll minutes | How often to check Sentry (default 5) |
| Snooze minutes | How long **Later** hides an issue (default 30) |
| Also notify when an issue comes back or gets worse | On by default, see [Notifications](#notifications) |
| Quiet hours | No notifications between two times of day, in your local time and also over midnight (off by default, 20:00 to 09:00 when you switch them on) |
| Issues per load | How many issues the Issue window lists before **Show more**, 5 to 100 (default 10) |
| Claude command | The command that starts Claude Code (default `claude`) |
| Open Claude in | **Terminal** (default) or **Claude Desktop**: the main button in the Issue window. Claude Desktop shows the prompt for you to send and asks you to confirm the folder |
| Start at login | Start Bugbell when you log in |
| Project mapping | One line per Sentry project: `sentry-project = /path/to/repo` |

A project mapping looks like this:

```
web-backend = /path/to/web-backend
web-frontend = /path/to/web-frontend
```

**Test connection** runs one check and shows how many issues it found, or the error.

### Menu bar

| Item | What it does |
|---|---|
| Status line | "Watching, 2 new", "Quiet until 09:00", "Paused", "Set up in Settings" or the last error |
| Review issues | Says how many issues are new and opens the Issue window with them; the other views show all of yours, everyone's and the resolved ones |
| Check now | Checks Sentry right away |
| Pause or Resume | Pause stops all checks until you resume |
| Prompt templates... | Opens the template editor |
| Settings... | Opens Settings |
| Quit Bugbell | Quits Bugbell |

## Use it from Claude Code (MCP)

The same binary run as `bugbell mcp` is a stdio [MCP](https://modelcontextprotocol.io) server over Bugbell's own
state, settings and token. Add it to Claude Code once:

```bash
claude mcp add --scope user bugbell -- /Applications/Bugbell.app/Contents/MacOS/bugbell mcp
```

On Windows and Linux use the path of `Bugbell.exe` or `bugbell` instead.

Then, in any Claude Code session, ask what is new. Claude can use these tools:

| Tool | What it does |
|---|---|
| `list_issues` | Lists pending, snoozed or all issues, with the mapped repository folder |
| `get_issue` | Shows everything Bugbell stored about one issue |
| `check_now` | Checks Sentry now, with the same rules as the menu bar app |
| `list_templates` | Lists the prompt templates: the built-ins and your own, with their ids |
| `get_prompt` | Returns the prompt for an issue and a template id (`verify`, `reproduce`, `plan`, `fix`, `open` or one of your own), filled in the same way as the Issue window |
| `set_status` | Marks an issue later, ignored or handled (shown as Opened in the Issue window) |

The MCP mode never opens a terminal, never changes anything in Sentry and never returns your token. Claude works in
the session you are already in. The menu bar app and the MCP server share the same state file safely, so both see the
same list.

### Skill

`resources/skill/SKILL.md` is a Claude Code skill that tells Claude how to use these tools: check for new issues, show
a short table, ask which issue and action, get the prompt and follow it, safety check first. Copy it to
`~/.claude/skills/bugbell/SKILL.md` to use it in every project.

## Where files live

| File | macOS |
|---|---|
| `settings.json` | `~/Library/Application Support/io.github.shibbirweb.bugbell/` |
| `templates.json` | the same folder, once you change a template |
| `state.json` | the same folder |
| Prompt files | `prompts/` in the same folder, one `<short id>-<time>.md` per launch, removed after 30 days |

On Linux the files go to `~/.config/bugbell/` (settings and templates) and `~/.local/share/bugbell/` (state and
prompts), and on Windows to `%APPDATA%\shibbirweb\bugbell\config\` (settings and templates) and
`%APPDATA%\shibbirweb\bugbell\data\` (state and prompts).

## Privacy

- Bugbell only sends GET requests to the Sentry server you configured. It never writes to Sentry.
- The token lives only in the system keychain. It is never written to a file, logged or returned over MCP.
- Your own issues (titles, links, counts, times and your name as the assignee) are kept in `state.json`, and prompts in
  `prompts/`, on your machine only. When Refresh finds that one of your issues now belongs to someone else, that name is
  in `state.json` until the next check takes the issue off your list.
- When Claude was started for an issue is kept in `state.json` too: the time, the template's name and the app, not the
  prompt.
- An issue's latest event is only held in memory while the Issue window is open. What a template asks for goes into the
  prompt: error messages, file names, source lines, tags, breadcrumb messages and the request's address. Local
  variables, the affected user, cookies, headers, the request body and query strings never do. An error message can still
  hold personal data that your app wrote into it.
- Other people's names and issues are only held in memory while the Issue window is open. When you open Claude for one of
  them, Bugbell saves its Sentry id, that start and the prompt.
- The Details tab shows more than a prompt ever gets: local variables, the affected user, headers, cookies and the request
  body, as far as Sentry has them. All of it is held in memory for the issue on screen only. It is never written to a
  file, logged, put into a prompt or returned over MCP. What you copy yourself goes to the clipboard.
- Bugbell sends nothing anywhere else: no analytics, no telemetry.

## Building

### macOS app

Build the release binary, then wrap it in `Bugbell.app`:

```bash
cargo build --release
scripts/bundle-macos.sh target/release/bugbell
open dist/Bugbell.app
```

The script only uses tools that come with macOS and the Command Line Tools. It builds `dist/Bugbell.app` with the
binary, `Info.plist` from `resources/macos/Info.plist` (version from `Cargo.toml`, no Dock icon, the text macOS shows
when Bugbell asks to control Terminal) and an icon made with `iconutil` from `resources/icons/AppIcon.iconset/`, then
signs the bundle ad hoc. It never builds the binary itself, so the Release workflow passes it the Apple Silicon, Intel
or universal binary. `dist/` is ignored by git and survives `cargo clean`.

Run the app from the bundle, not from `target/`: macOS shows notifications and the Login Items entry only for a
bundled app. Start at login uses the macOS Login Items service (macOS 13 or later) and appears under
**System Settings > General > Login Items > Open at Login**.

### Building on Windows

Install Rust with the MSVC toolchain and the Visual Studio Build Tools ("Desktop development with C++"), then run
`cargo build --release` and start `target\release\bugbell.exe`. The HTTPS library builds `aws-lc-sys`, which may
also need CMake and NASM. `scripts/package-windows.sh` packs the zip in Git Bash with 7-Zip.

### Building on Linux

On Debian or Ubuntu:

```bash
sudo apt-get install -y pkg-config libxkbcommon-dev libxkbcommon-x11-dev libfontconfig-dev libxcb1-dev
cargo build --release
```

`scripts/package-linux.sh target/release/bugbell` packs the archive. The program starts on systems with the same or a
newer C library, so the release is built on Ubuntu 22.04.

## Releasing

Releases are made only by the Release workflow in GitHub Actions; nothing is released by hand.

1. As you work, add a line for every user-visible change under `## [Unreleased]` in `CHANGELOG.md`, in `### Features`
   or `### Fixes`.
2. Open the repository's **Actions** tab, choose **Release**, click **Run workflow** on `main` and pick `patch`,
   `minor` or `major`.
3. The workflow does the rest: it bumps the version in `Cargo.toml`, turns the Unreleased section into the new
   version's section, commits and tags `chore(release): vX.Y.Z`, builds the files for macOS (Apple
   Silicon, Intel and universal), Windows and Linux, each with a SHA-256 file, and publishes the GitHub release with that
   CHANGELOG section as its notes when all of them are there.

If a run fails after the tag was pushed, nothing is published yet. Choose **Re-run failed jobs** on that run (the usual
cause is that GitHub lost one of its machines), or run the workflow again: it finishes the same version instead
of bumping again.

## License

Bugbell is open source under the [MIT license](LICENSE.md). Third-party licenses are listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Bugbell is not affiliated with Sentry or Anthropic.

The user interface is made with [GPUI Kit](https://gpui-kit.com), under the Apache License 2.0.
