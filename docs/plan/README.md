# bugbell: Bugbell, Sentry assignments to Claude Code

A small cross-platform menu bar (tray) app in Rust with a native UI (Slint today, moving to GPUI in parts 7f to 7h, D46), plus an MCP server mode and a Claude Code skill so Claude can use it directly. Open source under MIT, released from GitHub (macOS first, Windows and Linux later). It polls Sentry with the user's personal token for unresolved issues assigned to them, shows a notification for each new one, lets the user pick what to do (verify, reproduce, plan, fix, just open, later, ignore) with an editable prompt, and opens Claude Code in a terminal in the mapped local repo. It does not use a Sentry webhook, a Sentry integration or Slack, and it never changes anything in Sentry.

The work is split into 9 short parts. Run each part in its own new session so the context stays small.

## How to start a part

The advisor (the session that wrote this plan, or any session asked to run it) starts each part in a new session by itself, checks it from these files and moves on until the plan is done.

To start a part by hand, start a new session with one line:

```
Continue bugbell part N from docs/plan/README.md.
```

The session then:

1. Reads this README (rules, formats, Status, Handoff).
2. Reads `part-NN-*.md` and only the files that part lists under "Read first".
3. Does the steps in order, writes results into the shared files, ticks the part in Status and rewrites Handoff.
4. Stops. It does not start the next part. Its last message starts with `Part N done: <one fact>` or `Part N blocked: <reason>`.

From split-plan-skill a part session needs only its runner checklist, `references/running-a-part.md` in the skill's folder (install with `npx @shibbirweb/split-plan-skill`; the maintainer's local path is in `private.local.md`).

Do the parts in the order of the Status list. A later part depends on an earlier part's result.

## Base

| What | Value | Checked |
|---|---|---|
| App folder | this repository, a git repository on `main` (D20), GitHub `shibbirweb/bugbell` public (D22) | 2026-12-18 |
| Rust toolchain | `rustc 1.98.1`, `cargo 1.98.1` | 2026-12-18 |
| macOS build tools | Xcode Command Line Tools at `/Library/Developer/CommandLineTools`. No full Xcode, and none may be installed. | 2026-12-18 |
| Claude Code CLI | `claude` on PATH | 2026-12-18 |
| Maintainer's Sentry org, projects and repo folders (manual tests only) | in `docs/plan/private.local.md` (git-ignored, never pushed) | 2026-12-18 |
| Crate versions (latest on crates.io) | `slint` 1.19.1, `slint-build` 1.19.1, `tray-icon` 0.28.0, `notify-rust` 4.19.0, `keyring` 4.2.0, `ureq` 3.6.0, `serde` 1.0.230, `serde_json` 1.0.157, `directories` 6.0.0, `auto-launch` 0.6.1, `arboard` 3.7.0, `image` 0.25.10 | 2026-12-18 (`cargo search`) |

The maintainer's org, project and folder names (private file) belong in the maintainer's own Settings, never in the app's code, defaults, tests or README.

## Rules for every part

- Code goes in this repository; plan files only in `docs/plan/`. Touch no other repository.
- Plan files live in the main checkout's `docs/plan/` (D26). A part working in a worktree edits the plan there (`<main checkout>/docs/plan/`), never its worktree's copy; the advisor commits plan changes on `main`. Local-only details (the maintainer's Sentry values, skill folder paths, the private-name list) are in `docs/plan/private.local.md`, which is git-ignored: read it when a step needs them and never copy its contents into a tracked file.
- The app's code, tests, fixtures and README are generic: no names from the maintainer's employer or private projects, org slugs, project slugs, people or paths (the list is in `private.local.md`). Use placeholders such as `acme`, `web-backend`, `/path/to/repo`. (It may be published later.)
- Folder layout and style as in "Architecture" below (Laravel Rust style, D18). Logic in `actions/` and `services/`; UI toolkit code (Slint, later GPUI) only in `ui/`; real tests for every action and service.
- The Sentry token is never printed, logged, written to a file, put in a test, or read back into the chat. It lives in the system keychain only. Tests use fake tokens such as `test-token`.
- The app only reads from Sentry (GET requests). It never resolves, assigns or edits anything.
- No full Xcode, no Tauri, no web view, no Electron, no npm. Only `cargo` and the Xcode Command Line Tools (`codesign`, `plutil`).
- Disk space: keep Rust build output small and remove it when done. In `Cargo.toml` set `[profile.dev] debug = "line-tables-only"` and `[profile.dev.package."*"] debug = false`. At the end of every part, after tests and results are recorded, run `cargo clean` in the app folder and record the freed size (`du -sh target` before) in Handoff. Anything a later part needs from a build (the `.app`, release zips) is copied to `dist/` (git-ignored) before cleaning. Never delete `~/.cargo/registry` or anything outside the app folder.
- Long commands (first `cargo build`, `cargo test` on a cold cache) run in the Terminal panel with its tab linked, not hidden in the background.
- No subagents. Search and read directly.
- Git (D20, D22): the repository is a git repository on `main` with the repo-local identity `MD. Shibbir Ahmed <shibbirweb@gmail.com>` (never change the global identity), remote `origin` = the public GitHub repo `shibbirweb/bugbell`. Each part ends with one commit of its own work: `git add -A` and `git commit -m "feat: <part summary>"` (or `fix:`), one line, no Co-Authored-By or AI credit, then pushes its own branch (`git push -u origin <branch>`). Only the advisor merges into `main` and pushes `main`. Never tag, never create a release.
- Issues: each part has a GitHub issue (Parts table, Issue column). Commits reference their part's issue: `feat:[#N] <summary>` (or `fix:[#N] <summary>`).
- Parallel parts (D21): work only in your own worktree and branch; commit there, never on `main`, never merge. Shared plan files: re-read README just before writing; tick only your own Status line and add your own block to Handoff headed `Part <n>:` instead of replacing the other part's. New facts use your own id range: part N uses F<N>01 onward (part 3: F301, F302, ...). Run `cargo clean` in your worktree at the end.
- Keep the laptop light (D22): in a worktree, never run `cargo build`, `cargo test`, `cargo clippy` or `cargo check` locally. Where a part file says to run tests or clippy, push the branch and read GitHub Actions instead (`gh run watch` on the run for your branch, `gh run view <id> --log-failed` on failure), fix, push again. `cargo fmt` is fine locally. A local build is allowed only for a step that needs the user to click or watch the running app (parts 5, 6 step 8, 7), only after CI is green, only when the advisor says no other part is building, and is followed by `cargo clean`.
- Merge safety for parallel parts (D27): each parallel part owns its own files. Parts 3 and 4: only their `src/` and `tests/` files, plus one line each in `Cargo.toml` dependencies, `src/support/errors.rs` and `mod.rs` files. Part 8: `.github/workflows/ci.yml`, `release.yml`, `.github/scripts/`, `CHANGELOG.md`, the `version` line of `Cargo.toml`, and one rule line in `AGENTS.md`; never `README.md`. Part 8c: `website/` and its `.gitignore` lines only, until 8b is merged. Part 8b: `README.md`, `LICENSE.md`, `THIRD_PARTY_NOTICES.md`, `resources/icons/`, `resources/readme/`, `site/`, `.github/workflows/pages.yml`, and one Style line in `AGENTS.md`. Touch nothing owned by another part running at the same time.
- Parts 5 and 6 (D33): no local Rust builds at all. Part 5 adds a `build` job to `.github/workflows/ci.yml` that runs `cargo build --release` on `macos-latest` (Apple Silicon, like the maintainer's Mac) and uploads the binary as the artifact `bugbell-macos-arm64` for every branch. For a manual check, download it with `gh run download <run id> -n bugbell-macos-arm64 -D /tmp/bugbell-<part>` and run it from there; delete it afterwards. File ownership while they run in parallel: part 5 owns `src/main.rs`, `src/app.rs`, `src/ui/`, `src/jobs/`, the keychain and notifier implementations, `resources/ui/`, `resources/icons/*.png` and `ci.yml`; part 6 owns `src/console/`, the state lock in `src/models/issue.rs`, `resources/skill/` and `tests/mcp.rs`, and exposes `pub fn run() -> std::process::ExitCode` in `src/console/mcp.rs` without touching `src/main.rs` or `src/app.rs` (the advisor adds the `mcp` dispatch line when merging). Both may add their own lines to `Cargo.toml` and `src/lib.rs`.
- Rust style: `cargo fmt` clean, `cargo clippy --all-targets -- -D warnings` clean, `if` always with braces (Rust requires it), name parameters after the thing they hold (`issue_id`, not `id`).
- Default every field read from the Sentry JSON so a missing key never errors (`#[serde(default)]`, `Option<T>`).
- No em-dash characters in any file.

## Architecture

Laravel Rust style layout (D18), modelled on the `laravel/rust` starter and its `writing-laravel-rust-apps` skill (https://laravel.com/rust/docs/structure, read 2026-12-18). Bugbell does not use the Laravel Rust framework itself; it only follows its folders and style.

```

  AGENTS.md, CLAUDE.md      agent rules; CLAUDE.md is only "@AGENTS.md"
  README.md, LICENSE.md, CHANGELOG.md
  Cargo.toml                [lib] name = "app" (tests import app::...)
  build.rs                  slint-build compiles resources/ui/app.slint
  rustfmt.toml              max_width = 120
  .github/workflows/        ci.yml, release.yml
  resources/
    ui/                     app.slint, settings.slint, issues.slint
    icons/                  tray and app icons
    skill/SKILL.md          the Claude Code skill Bugbell ships to users (uses the MCP tools)
    macos/Info.plist        bundle template
  scripts/bundle-macos.sh
  src/
    main.rs                 dispatch only: no argument runs the tray app, `mcp` runs console/mcp.rs
    app.rs                  configure(): builds the services and the Watcher, wires them (composition root)
    lib.rs                  declares the modules
    config/                 settings.rs (Settings, ProjectMapping, load and save, mapping parser), paths.rs (app data folders)
    models/                 issue.rs: Issue, IssueStatus, IssueRecord, AppState and the state file load and save
    actions/                reconcile_assignments.rs, build_prompt.rs, take_issue_action.rs (domain operations, pure where possible)
    services/               sentry.rs, keychain.rs, notifier.rs, terminal.rs (each with its trait when tests need a fake), watcher.rs
    jobs/                   check_assignments.rs: the poll thread
    console/                mcp.rs: the stdio MCP server command
    ui/                     tray.rs, handlers/settings.rs, handlers/issues.rs (Slint glue, like http/handlers)
    support/                action.rs (Action enum), errors.rs, json_file.rs (JSON read and atomic write)
    testing.rs              shared test setup and fakes
  tests/                    one file per feature: reconcile.rs, issue_state.rs, settings.rs, sentry.rs, prompts.rs, terminal.rs, watcher.rs, mcp.rs
  dist/                     kept build outputs (git-ignored)
```

No `storage/`, `database/`, `public/` or `routes/`: there is no web server or database, and runtime files go in the system app data folder (File formats below).

Style (from the Laravel Rust skill): domain nouns for types and verbs for functions (`is_`, `has_` for predicates); high-level functions first, private helpers below; no catch-all `helpers`, `common` or `utils` modules; concrete types and visible control flow, with a trait only where a test needs a fake; a model's enums live in the model's file; split a module by responsibility, not line count; comments almost never, only for a non-obvious why; no extra documentation files beyond README, CHANGELOG, AGENTS and CLAUDE.

Flow: the poll thread (`jobs/check_assignments.rs`) wakes every `poll_minutes` (or on "Check now"), calls the Sentry service, and posts the result to the UI thread with `slint::invoke_from_event_loop`. The UI thread owns all state: `Watcher::apply_poll` reconciles, saves state, notifies and updates the tray count. Choosing an action in the Issue window calls `Watcher::apply_action`, which writes the prompt file and opens the terminal.

## Common rules for the app's AGENTS.md

Part 2 copies this list into `AGENTS.md` (section "Rules"), next to the layout and style from "Architecture". `CLAUDE.md` holds only `@AGENTS.md`, so Claude Code reads the same rules and other agents read `AGENTS.md` directly (D19). Generic wording only: the repository is public.

Git and pull requests
- Commit messages: `feat: <summary>` for features, `fix: <summary>` for fixes, one line. With a GitHub issue: `feat:[#12] <summary>` (no space before the bracket).
- No Co-Authored-By lines and no AI or tool credit in commits, pull requests, docs or code.
- Agents never stage, commit, push, tag or publish a release without the maintainer's go-ahead in chat. The maintainer pushes.
- Pull request test plans are plain bullet points, no checkboxes.
- Never the em-dash character anywhere (code, commits, PR text, docs). Use a comma, colon or period.

Working
- Plan first, check the plan, then change code. When something is ambiguous, ask before choosing; never implement a guess and mention it afterwards.
- Minimal, targeted changes: fix only what the root cause needs.
- Do numbered steps in order.
- Read the files next to a change before editing and follow their pattern.
- Search and read directly; no subagents.
- Fix dependency advisories by updating packages, never by removing them.
- Run long commands (builds, full test runs) where the maintainer can watch them, and run `cargo clean` when a build session ends to save disk space.
- Never print, log or commit a secret (tokens, keys). Tests use fake values.

Code
- `if` always with a full block, never a one-line form.
- Multi-line lists, struct literals and match arms: one item per line with a trailing comma (rustfmt does this).
- Name parameters and variables after the domain thing they hold (`issue_id`, not `id`).
- Default every value read from an external API so a missing key never errors (`#[serde(default)]`, `Option`, `unwrap_or_default`).
- A value used in one function stays a local variable, not a module constant.
- Logic lives in `actions/` and `services/`; UI handlers stay thin.
- Real tests for every action and service, in `tests/<feature>.rs`.

## Shared result files

| File | Written by | What it holds |
|---|---|---|
| `facts.md` | parts 1 to 6 | Facts a part verified by building or running code (crate APIs, feature flags, OS behavior) that later parts rely on |
| `checks.md` | part 9 | One row per end-to-end check, with result |

The rest of the output is the code itself in the repository.

### `facts.md` entry

`- F<nn> (<date>, part <n>): <fact>. Source: <crate file path:line, doc URL, or command and output>.`

Ids F01, F02, ... are stable and never reused; a wrong fact is marked `(dropped: <reason>)`, not deleted.

### `checks.md` row

| Column | Meaning |
|---|---|
| ID | C01, C02, ... (stable, never reused) |
| Check | What was done, in one line |
| Expected | What should happen |
| Result | pass, fail, or not run, with a short note |

## File formats the app uses

Config dir and data dir come from `directories::ProjectDirs::from("io.github", "shibbirweb", "bugbell")` (on macOS both land under `~/Library/Application Support/io.github.shibbirweb.bugbell/`; confirm in part 2).

`settings.json` (config dir):

```json
{
  "sentry_base_url": "https://sentry.io",
  "org_slug": "",
  "poll_minutes": 5,
  "snooze_minutes": 30,
  "claude_command": "claude",
  "open_claude_in": "terminal",
  "start_at_login": false,
  "issues_per_load": 10,
  "projects": [
    { "sentry_project": "web-backend", "repo_path": "/path/to/repo" }
  ]
}
```

`state.json` (data dir):

```json
{
  "baselined": true,
  "issues": {
    "<sentry issue id>": {
      "short_id": "WEB-1A",
      "title": "TypeError: ...",
      "project": "web-backend",
      "permalink": "https://.../issues/123/",
      "status": "pending",
      "snooze_until": null,
      "first_seen_by_app": 1766000000
    }
  }
}
```

`status` is one of `pending`, `snoozed`, `ignored`, `handled`. Prompt files: `<data dir>/prompts/<short_id>-<unix time>.md`.

Keychain entry: service `bugbell`, account `sentry-token`.

## Parts

| Part | Issue | File | Output |
|---|---|---|---|
| 1 | #1 | `part-01-scaffold-and-spike.md` | Cargo package, dependencies, and a spike proving tray + Slint (no window) + notification + keychain build and run on macOS without Xcode |
| 2 | #2 | `part-02-domain-and-state.md` | Domain types, ports, settings and state JSON stores, `reconcile`, with tests |
| 3 | #3 | `part-03-sentry-client.md` | `IssueSource` over the Sentry REST API with ureq, JSON model, tests against a local mock server |
| 4 | #4 | `part-04-prompts-and-launcher.md` | Prompt templates per action, prompt files, terminal launcher per OS, `WatcherService`, with tests |
| 5 | #5 | `part-05-ui-and-tray.md` | Slint Settings and Issue windows, tray menu, poll thread, notifications, wiring in `main.rs` |
| 6 | #6 | `part-06-mcp-and-skill.md` | `<binary> mcp` stdio MCP server over the app's state, a cross-process state lock, and `skill/SKILL.md` |
| 7 | #7 | `part-07-packaging.md` | macOS `.app` bundle script, start at login, memory and size measured |
| 7b | #13 | `part-07b-issue-window.md` | Claude Desktop launch option, Issue window empty state, New / All assigned switch (D37) |
| 7c | #14 | `part-07c-prompt-templates.md` | Editable and user-defined prompt templates with placeholders, a Templates window, MCP support (D39) |
| 7e | #16 | `part-07e-list-paging.md` | Issue window lists a page at a time with Show more; "Issues per load" setting, default 10; the background check is unchanged (D42) |
| 7d | #15 | `part-07d-ui-polish.md` | Polished, professional look for the Settings, Issue and Templates windows and the tray menu, after 7 and 7c are merged (D41) |
| 7f | #17 | `part-07f-gpui-trial.md` | A trial app on a branch (never merged) that checks GPUI with the tray, the look, memory and size, and ends with the user's go or no-go (D46, D48) |
| 7g | #18 | `part-07g-gpui-shell-and-settings.md` | App shell, tray wiring, theme and Settings window on GPUI, on branch `gpui` (D49) |
| 7h | #19 | `part-07h-gpui-issues-and-templates.md` | Issue and Templates windows on GPUI, Slint removed, README screenshots; the branch is then merged (D49) |
| 8 | #8 | `part-08-release-workflow.md` | Release workflow (D23): automatic version bump, CHANGELOG section as release notes, macOS arm64 and Intel zips; Windows and Linux jobs written but off |
| 8b | #9 | `part-08b-readme-and-diagram.md` | README with logo header, LICENSE.md, THIRD_PARTY_NOTICES.md, logo SVGs, interactive diagram page and static SVG, Pages workflow (D27) |
| 8c | #12 | `part-08c-landing-page.md` | Next.js static landing page in `website/` with shadcn/ui, Magic UI and Motion, deployed to GitHub Pages with the diagram at `/diagram/` (D28) |
| 9 | #9 | `part-09-docs-and-check.md` | README, LICENSE, third-party notices, full test and lint run, end-to-end checks in `checks.md` |

Parallel runs (D21, D27): parts 3 and 4 may run at the same time after part 2, and parts 8 and 8b need no Rust code from them, so they run alongside 3 and 4. Parts 5 and 6 after 3 and 4 are merged; part 7 after 5 and 6 are merged. Part 9 runs alone, last. Parallel parts each run in their own git worktree at `worktrees/part-<n>` (git-ignored) on branch `part-<n>`, created by the advisor with `git worktree add`; the advisor merges them into `main` once both pass their checks and CI, then removes each worktree (`git worktree remove`) and its local build output so no `target/` is left behind.

## Status

- [x] Plan drafted 2026-12-18.
- [x] Part 1 scaffold and spike (2026-12-18)
- [x] Part 2 domain and state (2026-12-18)
- [x] Part 3 Sentry client (2026-12-18, merged into `main`)
- [x] Part 4 prompts and launcher (2026-12-18, merged into `main`)
- [x] Part 5 UI and tray (2026-12-18, merged into `main`; manual check moved to part 7, D34)
- [x] Part 6 MCP and skill (2026-12-18, merged into `main`; manual check moved to part 7, D34)
- [x] Part 7 packaging (2026-12-19, merged into `main`)
- [x] Part 7b Issue window and Claude Desktop (2026-12-19, merged into `main`)
- [x] Part 7c prompt templates (2026-12-19, merged into `main`)
- [x] Part 7e list paging (2026-12-19, merged into `main`)
- [x] Part 7d UI polish (dropped 2026-12-23, not merged: the windows are rebuilt in GPUI instead, D47)
- [x] Part 7f GPUI trial (2026-12-23, go; branch `part-7f` is never merged)
- [ ] Part 7g GPUI shell and Settings window
- [ ] Part 7h GPUI Issue and Templates windows
- [x] Part 8 release workflow (2026-12-18, merged into `main`)
- [x] Part 8b README, license and diagram (2026-12-18, merged into `main`)
- [x] Part 8c landing page (2026-12-18, merged into `main`)
- [ ] Part 9 docs and check

## Decisions

- D1 (2026-12-18): poll the Sentry REST API with the user's personal token (read scopes: Issue and Event, Project, Organization). Reason: the user has no Sentry org admin rights, so no webhook or internal integration; the user ruled out reading Slack.
- D2 (2026-12-18): Rust with a native Slint UI, cross-platform, no web view and no full Xcode. Reason: user wants low memory and no heavy toolchain; Tauri was rejected as browser based.
- D3 (2026-12-18): Slint over egui. Reason: Slint can run its event loop with no window open and show or hide windows on demand, and has a software renderer for low idle memory.
- D4 (2026-12-18): the user picks the action per issue when it arrives (Verify it's real, Reproduce locally, Investigate and plan, Fix it, Just open a session, Later, Ignore), and can edit the prompt before it is sent. Reason: user asked for it to be flexible.
- D5 (2026-12-18): nothing interrupts the user: a notification plus a tray count; the Issue window opens only when the user clicks. Reason: the user may be in the middle of other work.
- D6 (2026-12-18): every prompt tells Claude to check `git status` and the current branch first, and to stop and ask before switching branches or editing when there are uncommitted changes or another task's branch is checked out. Reason: a new session must not break work in progress.
- D7 (2026-12-18): the first successful poll only records the issues already assigned (`baselined`), without notifying. Reason: avoid a burst of notifications for old assignments.
- D8 (2026-12-18): the token is stored only in the system keychain (`keyring` crate). Reason: never in a file or in Git.
- D9 (2026-12-18, assumed): the app identifier is `io.github.shibbirweb.bugbell` and the code stays free of the maintainer's employer and project names. Reason: the user publishes standalone tools under the `shibbirweb` GitHub account.
- D10 (2026-12-18): Claude Code opens in a new terminal window with `claude "$(cat <prompt file>)"` in the mapped repo folder, plus a "Copy prompt" button as a fallback. Reason: works with only the CLI; avoids quoting multi-line prompts on the command line.
- D11 (2026-12-18): the same binary run as `<binary> mcp` is a stdio MCP server with tools list_issues, get_issue, check_now, get_prompt, set_status, plus a Claude Code skill in `skill/`. Reason: the user wants to connect Claude to the app and work on new issues from any session.
- D12 (2026-12-18): the MCP mode never opens a terminal, never edits Sentry and never returns the token; `state.json` is shared with the tray app under a file lock. Reason: Claude works in its current session; two processes write the same state.
- D13 (2026-12-18): published as open source on the user's GitHub under the MIT license, with release builds per OS from a GitHub Actions Release workflow: macOS (Apple Silicon and Intel) first, Windows and Linux later. Reason: user's request.
- D14 (2026-12-18, assumed): macOS builds are ad hoc signed, not notarized, with a "first open" note in the README; notarization stays a commented step for later. Reason: notarization needs a paid Apple Developer account.
- D15 (2026-12-18, assumed): Slint is used under its Royalty-free Desktop license, which allows an MIT app but asks for attribution; part 9 adds it to the README and an About line. Reason: Slint is not MIT itself; verify the exact terms in part 1 from the crate's LICENSE file.
- D16 (2026-12-18): the app is named Bugbell (folder and crate `bugbell`, bundle `Bugbell.app`, keychain service `bugbell`). Reason: the user picked it; it avoids "Sentry" in the product name (trademark), and the description says "for Sentry" instead.
- D17 (2026-12-18): every part ends with `cargo clean` in the app folder, dev builds carry minimal debug info, and kept build outputs live in `dist/`. Reason: the user wants Rust build output cleared to save disk space; each part then rebuilds from the local crate cache, which takes a few minutes but no download.
- D18 (2026-12-18): follow the Laravel Rust folder layout and style (config, models, actions, services, jobs, console, support, resources, testing.rs, AGENTS.md and CLAUDE.md, `[lib] name = "app"`, max_width 120), without using the framework; traits only where tests need fakes. Reason: the user wants a standard, scalable structure they already know from Laravel; the framework itself is for web apps.
- D19 (2026-12-18): `AGENTS.md` carries the maintainer's common project rules (list above "Shared result files") and `CLAUDE.md` imports it. Reason: the user asked for a CLAUDE.md with the rules they use in every project; AGENTS.md keeps them readable by other agents too. The user confirmed the rules list, including the commit format without a Jira ticket (`feat: <summary>`, or `feat:[#12]` with a GitHub issue), on 2026-12-18.
- D20 (2026-12-18): the app folder is its own git repository (`main`, repo-local personal identity, `.gitignore` for `target/`, `dist/`, `.DS_Store`), created by the planner, and every part commits its work at the end. Reason: the user asked for commits under their personal name and email; pushes stay with the user.
- D21 (2026-12-18): run independent parts two at a time in separate git worktrees (3 with 4, 5 with 6, 7 with 8), the advisor merging each pair into `main` after checks. Reason: the user asked to finish faster with multiple worktrees; two at a time keeps two cold Rust builds (about 4 minutes and 1.8 GB each) from overloading the laptop.
- D22 (2026-12-18): public GitHub repo `shibbirweb/bugbell` (gh signed in as shibbirweb); `.github/workflows/ci.yml` runs fmt, clippy and tests on `macos-latest` for every pushed branch; part sessions push their own branches and use CI instead of local builds; worktrees live in `worktrees/` (git-ignored); the advisor merges each pair into `main` after checks and pushes `main`. Reason: the user chose public (free macOS CI), allowed sessions to push and the advisor to merge, and wants the laptop kept light.
- D23 (2026-12-18): releases run only from the GitHub Actions Release workflow (manual run with a `bump` choice): it bumps the version in `Cargo.toml`, turns `## [Unreleased]` in `CHANGELOG.md` into the new version's section, commits and tags as `github-actions[bot]` (`chore(release): vX.Y.Z`, the Conventional Commits release message used by standard-version and similar tools, chosen by the user as "the standard"), builds the macOS zips and publishes the GitHub release with that CHANGELOG section as its notes. Reason: the user wants no hand releases and automatic version bumps and release notes from CHANGELOG.md.
- D24 (2026-12-18): the app README shows a user-facing architecture diagram made with the architecture-diagram skill: a static SVG in the README (GitHub runs no scripts there) linking to the interactive version in `site/index.html`, served by GitHub Pages. Reason: the user wants an interactive diagram that shows people how Bugbell helps.
- D25 (2026-12-18): the logo is a ladybug shaped like a bell: `assets/tray-template.svg` (one colour, used as a macOS template image in the menu bar) and `assets/app-icon.svg` (colour, for the app, README and releases), drafted by the planner and approved by the user on 2026-12-18. The app README opens with the logo, a tagline and the menu bar icon (part 9). PNGs are rendered once and committed, so the build needs no SVG library. Reason: the user asked for a Bugbell logo in the tray menu.
- D26 (2026-12-18): the plan moved from the maintainer's workspace into this repository at `docs/plan/`, with private details (Sentry values, local paths, private-name list) in the git-ignored `docs/plan/private.local.md`. Reason: the user wanted the plan inside the project; the repository is public.
- D27 (2026-12-18): parts 8 (release workflow) and the new 8b (README, license, diagram) run now, beside 3 and 4, since builds happen on CI and neither needs their code; part 8 calls `scripts/bundle-macos.sh`, which part 7 writes later, and part 9 keeps only the final README details and the end-to-end checks. Reason: the user asked to run more parts at the same time now that the laptop builds nothing.
- D28 (2026-12-18): a landing page in `website/`: Next.js static export with basePath `/bugbell`, shadcn/ui, Magic UI for ready-made animated pieces and Motion for custom animation, light and reduced-motion friendly, deployed to GitHub Pages; the interactive diagram moves to `/diagram/` inside it. It runs now beside the others, touching only `website/` until part 8b is merged. The user asked to watch it locally, so its session runs `npm install` once (after the user's yes) and the Next.js dev server; builds stay on CI. Reason: the user wants a free static site under their GitHub Pages and chose these libraries for flexible, fast animation.
- D29 (2026-12-18): the website uses Bun instead of npm (`bun install`, `bun dev`, `bun run build`, `bun.lock`, `oven-sh/setup-bun` in CI). Reason: the user asked for Bun.
- D30 (2026-12-18): the website follows the golden ratio everywhere: 61.8 / 38.2 layout splits, Fibonacci spacing (2 to 144 px), a type scale by phi from 16 px with 1.618 line height, 1.618:1 aspect ratios, and durations from the same scale, all as shared design tokens. Reason: the user asked for a golden ratio structure across the site. (dropped 2026-12-18: the user preferred the earlier design; the site goes back to it, D32.)
- D31 (2026-12-18): the website footer ends with a giant, page-wide "Bugbell" wordmark in a distinctive style (cut off at the bottom edge, logo-colour gradient or outline, the logo in place of a dot or counter, letters rising in on scroll). Reason: the user asked for a big, unique Bugbell wordmark in the footer.
- D32 (2026-12-18): the landing page returns to the design it had before the golden ratio rules (D30 dropped) and keeps only the giant footer wordmark from D31, sized and timed to fit that earlier design. Reason: the user saw both versions in the local preview and liked the earlier one better.
- D33 (2026-12-18): parts 5 and 6 run in parallel with no local Rust builds; CI builds an Apple Silicon release binary as an artifact for every branch, and manual checks run that download. Reason: the laptop is short on memory (8 GB RAM, swap nearly full), and the user wants it kept light.
- D34 (2026-12-18): parts 5 and 6 were merged without their manual checks, because GitHub had no Apple Silicon runner to build the app; the advisor added the `mcp` dispatch, swapped part 6's temporary keychain reader for part 5's `Keychain`, and re-enabled the binary MCP test at the merge. Both manual checks move into part 7, run on the bundled app. Reason: the user asked to merge now and to archive both sessions.
- D35 (2026-12-18): part 7 builds nothing on the laptop: `scripts/bundle-macos.sh` runs in the CI `build` job after `cargo build --release`, which uploads `Bugbell.app` (zipped with `ditto`) as an artifact; size and memory are measured on the downloaded app. Reason: the laptop has 8 GB RAM and was swapping, and the user wants it kept light.
- D36 (2026-12-19): on macOS, Start at login registers the running `Bugbell.app` with `SMAppService` (macOS 13 or later) through `auto-launch` 0.6.1 (`MacOSLaunchMode::SMAppService`), not the AppleScript login item or a LaunchAgent plist; other systems use the crate's default with the binary path. Reason: the user chose it: it shows under Open at Login, needs no Automation prompt and follows the app if it moves (F704).
- D37 (2026-12-19): new part 7b (issue #13), running beside part 7: an "Open in Claude Desktop" option next to "Start in terminal" using the documented `claude://code/new?q=&folder=` link, with a Settings default; a friendly empty state; and a New / All assigned switch so issues already assigned before the first run can be acted on. Reason: the user tried the app, wanted Claude Desktop as a choice, and saw an empty Issue window after the first run recorded 88 existing issues.
- D38 (2026-12-19): on Windows the Claude Desktop link is opened with `explorer <link>`, not the planned `cmd /c start "" <link>`. Reason: `cmd` splits an unquoted link at its `&` (between `q` and `folder`), and `std::process::Command` cannot pass the quotes `cmd` needs; `explorer` is also what `services/opener.rs` already uses for web links. Not run on Windows yet.
- D39 (2026-12-19): new part 7c (issue #14), beside part 7: prompt templates. The built-in actions become editable and resettable templates, the user can add their own, placeholders such as {link} and {repo} are filled from the issue, and the safety check is added unless a template turns it off. Templates live in their own `templates.json`, and the MCP `get_prompt` tool accepts template ids. Reason: the user's habit is to paste the Sentry link into Claude Code and let the Sentry MCP fetch it, and they want to set such prompts themselves.
- D40 (2026-12-19): templates get two placeholders beyond the plan's twelve: `{details}` (the issue header as before, lines with no value left out, the Repository line when mapped) and `{safety}` (where the safety block goes). The built-in bodies are `{details}`, the read-the-issue line, `{safety}` and the task, so they give exactly the prompts from before templates. With the switch on, a body without `{safety}` gets the block first; with it off, the `{safety}` paragraph is removed. `{note}` puts the note in place, otherwise it is added at the end as before. Reason: part 7c found that "safety first" and plain placeholders would change the built-in prompts (the safety block was third, and missing values would print empty lines); the advisor chose this option.
- D41 (2026-12-19): new part 7d (issue #15): a UI polish pass for the Settings, Issue and Templates windows and the tray menu, run after parts 7 and 7c are merged since both change these windows; behaviour stays the same. Reason: the user found the windows plain and asked for a polished, professional app look.
- D42 (2026-12-19): new part 7e (issue #16): the Issue window lists issues a page at a time (default 10, then Show more), with an "Issues per load" setting from 5 to 100. Only the list pages; the background check still reads every assigned issue, because `reconcile` needs the whole list to spot new and removed assignments. Runs after 7c and before 7d, since 7c, 7e and 7d all change the Settings and Issue windows. Reason: the user does not want every assigned issue shown at once and chose paging the window list over fetching fewer from Sentry.
- D43 (2026-12-19): part 7c's Templates window lists the variables as rows (placeholder, meaning, value for the sample issue, click to copy) above the sample preview, from one list in `build_prompt.rs`. Reason: the user asked for the available variables with their meaning and a sample preview; the one-line cheat sheet was too terse.
- D44 (2026-12-19): parts run their hands-on checks on the CI-built app themselves: download the artifact, open the app, drive the windows and tray with computer use (screenshots, clicks, typing), and read `settings.json`, `state.json`, `templates.json` and the prompt files. They hand the user only what a session must not do: macOS permission and security prompts (notifications, Automation for Terminal, login items), anything that would type or show the Sentry token (it is already in the keychain; never read or print it), and the final look approval in 7d (from screenshots). One app copy and one testing session at a time: ask the user before quitting a copy they started. Reason: the user asked the sessions to test by themselves.
- D45 (2026-12-19): sessions have no computer-use tools and UI scripting is refused, so the user does the clicking in hands-on checks. The session gives one short step at a time, waits for the user's result or screenshot, and checks the saved files (`settings.json`, `state.json`, `templates.json`, prompt files) itself. Replaces the clicking part of D44 until the user turns computer use on. Reason: the user chose to click themselves.
- D46 (2026-12-23): the UI moves from Slint to GPUI, through GPUI Kit (`gpui-kit`, Apache-2.0: GPUI plus ready-made styled components), with exact versions pinned. Replaces D2's and D3's choice of Slint; no web view and no full Xcode still hold. D15 ends when part 7h removes Slint. Reason: the user asked for GPUI because it will look better.
- D47 (2026-12-23): part 7d is dropped and not merged; the GPUI work starts from `main` at `69b3f2e`. Branch `part-7d` stays as a reference for layout and for its small non-visual pieces, which part 7h brings over (issue level, events and users, the count in Review issues, the tray menu order). Reason: the user chose to skip 7d and plan GPUI.
- D48 (2026-12-23): a trial (part 7f) comes before the switch, and the user decides on its results. Reason: GPUI draws on the GPU and may use more memory than the light app the user wants, it is before 1.0, and nobody has shown it working with `tray-icon` for this app.
- D49 (2026-12-23): parts 7g and 7h share the branch `gpui`, one after the other, and it is merged into `main` once, after 7h. Reason: Slint and GPUI cannot share one event loop, and `main` must always hold a complete app; two parts keep each session short.
- D50 (2026-12-23): go: Bugbell moves on with GPUI, so parts 7g and 7h run. The user's words, given in the advisor session and relayed to part 7f: "GPUI looks good". Reason: the look; the trial also showed that `tray-icon` works with GPUI, no full Xcode is needed, windows can be tested in CI, and idle memory is lower than with Slint (25.1M against 36.0M to 52.4M). Accepted cost to watch: an open window takes about 110M, peak 118.2M against 64.5M with Slint (F7f12).

## Handoff

Each part replaces this section when it ends.

Advisor (2026-12-19, written before compacting the advisor session):
- Merged into `main` and pushed: parts 1, 2, 3, 4, 5, 6, 7, 7b, 8, 8b, 8c. `main` is at the plan commit after part 7; CI green on `5c24db8` (fmt, clippy, tests, changelog, app build). Landing page live at https://shibbir.me/bugbell/ (GitHub Pages, shibbirweb.github.io redirects there).
- Merged: part 7c (prompt templates, issue #14), squashed into one commit on 2026-12-19.
- Merged: part 7e (list paging, issue #16), squashed into one commit on 2026-12-19.
- Dropped: part 7d (UI polish, issue #15), on 2026-12-23 (D47). Branch `part-7d` (head `bb929ef`, CI green) stays on GitHub as a reference; never merge it.
- Done: part 7f (GPUI trial, issue #17) on 2026-12-23 with a go (D50). Branch `part-7f` stays on GitHub and is never merged.
- Next: part 7g (issue #18), then 7h (issue #19), both in worktree `worktrees/gpui`, branch `gpui` from `main`, then the merge. Part 9 (final check, issue #9) runs alone, last.
- Standing user instructions: the user clicks through hands-on checks, guided one step at a time, and the session checks the saved files (D45); merge finished parts after their checks and CI; push `main` after merges; archive a part's session after its merge only when the user says so; remove merged worktrees; no local Rust builds (CI builds, `gh workflow run CI --ref <branch>` when GitHub has no Apple Silicon runner, never delete or force-push branches); scan for the private names in `private.local.md` before every push.
- The user is running the CI build of `main` from `/tmp/bugbell-main/Bugbell.app`.

Part 7f: (2026-12-23, done: go, D50)
- Done: steps 1 to 6 and 8. Trial binary `gpui-trial` on branch `part-7f` (head `0c36d29`, pushed, not merged, CI green in run 51190858315). Results in F7f01 to F7f13. Step 7 is partly proven: the menu, open, close, reopen and Quit worked (F7f11).
- Left for part 7g, to check with the user on the real app (F7f13): the notification seen on screen, typing and pasting by hand, Tab order, light and dark mode one by one, an open window coming to the front, no Dock icon.
- Watch in parts 7g and 7h: memory with a window open is about 110M, peak 118.2M, against 64.5M with Slint (F7f12); idle after closing is 25.1M (F7f03). Measure both again on the real app.
- Watch in parts 7g and 7h: Tab types a tab character in a GPUI Kit `Textarea` (F7f07), so the Projects editor, the prompt and the template body need their own Tab handling.
- For a dependency change that needs new crates: if Cargo cannot find a version that crates.io has, resolve once with an empty temporary `CARGO_HOME` (F7f06).
- Decisions: D50.
- Files: branch only: `src/bin/gpui_trial.rs`, `scripts/bundle-trial-macos.sh`, `.github/workflows/ci.yml`, `Cargo.toml`, `Cargo.lock`. Plan: `facts.md`, README (Status, D50, this block), uncommitted for the advisor. No local Rust build, so no `target/` to clean.
- Open questions: none.

- Done: part 2 (2026-12-18), on `main` in the repository (not a worktree). Package moved to the Laravel Rust style layout (D18): `[lib] name = "app"`, `rustfmt.toml` (`max_width = 120`), spike UI moved to `resources/ui/app.slint` (`build.rs` points there), `src/lib.rs` declares `actions`, `config`, `models`, `services`, `support` and `testing` (no `jobs`, `console`, `ui` or `app.rs` yet: no files for them). `AGENTS.md` (commands, layout table, style, the confirmed "Rules" list) and `CLAUDE.md` (`@AGENTS.md`) written (D19). Pure core: `models/issue.rs` (Issue, IssueStatus, IssueRecord, AppState with `load`, `save`, `mark`, `pending_issues`), `config/settings.rs` (Settings with README defaults, ProjectMapping, `load`, `save`, `parse_project_mappings`, `format_project_mappings`), `config/paths.rs` (`AppPaths::resolve`, `prompts_dir`), `support/action.rs` (Action with `all`, `label`, `is_launch`), `support/errors.rs` (AppError: Io, CorruptFile, UnknownIssue, InvalidMapping, NoHomeDir; plain enum with Display, no thiserror), `support/json_file.rs` (missing file gives defaults, an invalid file is an error and is never rewritten, writes go to `<name>.<pid>.tmp` then rename), traits `IssueSource` (`services/sentry.rs`), `SecretStore` (`services/keychain.rs`), `Notifier` (`services/notifier.rs`), `Launcher` (`services/terminal.rs`), and `actions/reconcile_assignments.rs`. `src/testing.rs` has `TempDir`, `sample_issue`, `sample_record` and fakes for the four traits (FakeIssueSource with `fail_with`, FakeSecretStore, FakeNotifier, FakeLauncher; recorders behind `Mutex`). Local run (before D22 reached this part): 38 tests pass (`tests/reconcile.rs` 12, `tests/issue_state.rs` 12, `tests/settings.rs` 14), `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean (Terminal tab c1). Spike `main.rs` unchanged apart from `cargo fmt`, still builds. Facts F19 to F21.
- Commit: `674eb90 feat:[#2] scaffold Bugbell in Laravel Rust layout with core model, state stores and reconcile` on `main` (repo-local identity, no AI credit), on top of the planner's `10d25ab`. It also carries part 1's files, which were untracked until now. Not pushed (the advisor's instruction for this part: never push). Tests and clippy passed before the commit; `cargo clean` ran just before it (`target/` is git-ignored).
- Left: push `main` (advisor or user), then parts 3 to 9 (3 with 4 in worktrees, D21).
- Results to carry forward:
  - `reconcile(state, fetched, now)` has no `snooze_minutes` argument (the plan's signature had one, but no reconcile rule uses it: `snooze_until` is set by `AppState::mark`). A snoozed record with no `snooze_until` counts as due.
  - The rule "a failed fetch never changes state" belongs to the caller: `reconcile` only accepts a fetched list. Part 4 must test it in the Watcher with `FakeIssueSource { fail_with: Some(..), .. }` (state and notifications unchanged).
  - `reconcile` notifies in fetch order and treats a repeated id in one fetch as one issue. Known issues get title and permalink refreshed; short_id and project are kept.
  - The mapping parser rejects a project mapped twice ("project X is already mapped on line N", reported on the second line). Paths are not checked for existence; part 5 may warn.
  - `Action` has no serde derive yet; part 6 adds one if the MCP `set_status` tool needs it. Part 3 adds AppError variants for HTTP and auth errors, part 4 or 5 for keychain errors (parts 3 and 4 both touch `support/errors.rs`: expect a small merge).
  - `Issue.count` and `user_count` are `Option<u64>`; Sentry sends `count` as a string, so part 3's wire struct converts it.
  - Fakes in `src/testing.rs` are compiled into the library (`#[doc(hidden)] pub mod testing`) because integration tests cannot see `cfg(test)` items.
  - rustfmt at `max_width = 120` still wraps method chains over 72 characters (F21).
- Disk: `target/` was 1.8G (`du -sh target`); `cargo clean` removed 5184 files, 1.8GiB. App folder is now 416K.
- Decisions: none new. D18 and D19 applied.
- Files: `Cargo.toml` (lib `app`, serde 1.0.230, serde_json 1.0.157, directories 6.0.0), `Cargo.lock`, `build.rs`, `rustfmt.toml`, `AGENTS.md`, `CLAUDE.md`, `resources/ui/app.slint` (moved from `ui/`), `src/lib.rs`, `src/testing.rs`, `src/actions/{mod,reconcile_assignments}.rs`, `src/config/{mod,paths,settings}.rs`, `src/models/{mod,issue}.rs`, `src/services/{mod,keychain,notifier,sentry,terminal}.rs`, `src/support/{mod,action,errors,json_file}.rs`, `tests/{reconcile,issue_state,settings}.rs`; `docs/plan/facts.md` (F19 to F21), this README (Architecture `support/` line, Status, Handoff).
- Open questions: none.

Part 4:
- Done (2026-12-18), in worktree `worktrees/part-4` on branch `part-4`: commit `4141c8b feat:[#4] add action prompts, prompt files, terminal launcher and Watcher`, pushed; CI run 50319014908 green (fmt, clippy, 81 tests: `tests/prompts.rs` 10, `tests/terminal.rs` 13, `tests/watcher.rs` 20). No local build (D22); `target/` never existed in the worktree, so no `cargo clean` was needed.
- Left: the advisor merges `part-4` into `main` together with part 3 (expect a small merge in `src/support/errors.rs`). The manual Terminal check (step 6) passed: the user saw both prompt lines in the new window (F404).
- Results to carry forward (API for parts 5 and 6):
  - `build_prompt(action, issue, repo_path: Option<&Path>, note: Option<&str>) -> Option<String>` (None for Later and Ignore; `repo_path` None leaves out the Repository line). Also `action_instructions`, `safety_rules`, `append_note`. Header lines with no value are left out, never printed empty.
  - `actions/take_issue_action.rs`: `plan_issue_action(..) -> IssueActionPlan { UpdateStatus | Launch { repo_path, prompt } }`, `preview_prompt`, `find_repo_path`. A non-blank edited prompt replaces the built one; the note is appended to either.
  - `services/terminal.rs`: `TargetOs { MacOs, Linux { terminal }, Windows }`, `LinuxTerminal` (x-terminal-emulator `-e`, gnome-terminal `--`, konsole `-e`, xterm `-e`, searched in that order), `CommandSpec`, `launch_command`, `find_linux_terminal(&[PathBuf])`, `write_prompt_file(prompts_dir, short_id, prompt, now)` (name `<short_id>-<now>.md`, short id reduced to `[A-Za-z0-9_-]`, deletes prompt files whose name time is more than 30 days old), `TerminalLauncher::for_this_os()` / `new(Option<TargetOs>)`. `open` errors before spawning on a missing repo folder (`RepoFolderMissing`) or no terminal (`NoTerminal`); it does not wait for or check the child's exit code (a declined macOS Automation prompt is silent, F402).
  - `services/watcher.rs`: `WatcherServices { issue_source, secret_store, notifier, launcher }` as `Arc<dyn Trait + Send + Sync>`; `Watcher::new(data_dir, settings, services)`, `settings()`, `update_settings`, `fetch_now()`, `apply_poll(fetch_result, now) -> PollOutcome { pending_count, last_error }`, `apply_action(issue_id, action, edited_prompt, note, now)`, `prompt_preview(issue_id, action) -> Result<Option<String>>`; free fn `fetch_assignments(source, secret_store, settings)` for the poll thread (no org slug or no token gives `NotSetUp` without a request). The Watcher reloads `state.json` before every change and saves after, so it keeps no stale copy (helps part 6). It keeps the last fetched `Issue`s in memory for full prompt headers; before the first fetch of a run it builds the header from the saved record.
  - New `AppError` variants (own lines at the end of the enum and of `Display`): `NotSetUp`, `UnmappedProject { project }` ("No repo folder mapped for project X"), `RepoFolderMissing { repo_path }`, `NoTerminal`, `LaunchFailed { program, message }`. Expect a small merge with part 3 in `src/support/errors.rs`.
  - `FakeNotifier` and `FakeLauncher` in `src/testing.rs` gained `fail_with: Option<AppError>` (last field, `Default` still works).
  - Windows and Linux command shapes are tested only as strings; neither was run on a real system. On Windows, PowerShell 5.1 may mangle double quotes inside the prompt when it passes it to a native `claude`; check when Windows builds start.
- Decisions: none new.
- Files: `src/actions/{build_prompt,take_issue_action,mod}.rs`, `src/services/{terminal,watcher,mod}.rs`, `src/support/errors.rs`, `src/testing.rs`, `tests/{prompts,terminal,watcher}.rs`; `docs/plan/facts.md` (F401 to F404), this README (Status line, this block).
- Open questions: none.

Part 8:
- Done (2026-12-18), in worktree `worktrees/part-8` on branch `part-8`: commit `bd939e8 feat:[#8] add the Release workflow, CHANGELOG.md and its check script`, pushed; CI run 50318973728 green (`fmt, clippy, test` and the new `changelog` job). The part file says "nothing pushed"; the advisor's brief and D22 replace that with "push the branch, never tag or run Release". No tag, no release, Release workflow never run. No local build; `target/` never existed in the worktree.
- Files: `.github/workflows/release.yml` (new), `.github/workflows/ci.yml` (new `changelog` job on `ubuntu-latest`; commented `test-linux` and `test-windows` jobs), `.github/scripts/changelog-section.sh` (new: `check`, `print <version|Unreleased>`, `release <version> <date>`), `CHANGELOG.md` (new, Features list for parts 1 to 7), `Cargo.toml` (only `version = "0.0.0"`), `AGENTS.md` (one rule line at the end of "Git and pull requests"). `README.md` untouched. `Cargo.lock` left alone on purpose (merge safety with parts 3 and 4): it still says `bugbell 0.1.0`, which cargo rewrites on the next build; the Release prepare job runs `cargo update --workspace` before committing, and the build jobs use `--locked`.
- Release flow (D23): `workflow_dispatch` with `bump` (patch, minor, major), only from `main`. `prepare` (ubuntu): checks CHANGELOG, reads the `[package]` version, bumps it, moves `## [Unreleased]` to `## [X.Y.Z] - <UTC date>` (fails when Unreleased has no `- ` item), sets Cargo.toml, `cargo update --workspace`, rewrites `Bugbell-<old>-` and `releases/download/v<old>/` in README.md, commits `chore(release): vX.Y.Z` as `github-actions[bot]`, annotated tag `vX.Y.Z`, `git push --atomic` of main and the tag. If the tag for the current Cargo.toml version exists but has no GitHub release, it skips the bump and finishes that version. `macos` matrix on `macos-latest` (aarch64 and x86_64, F801) builds `--release --locked --target`, runs the bundle script, `codesign --verify`, zips with `ditto -c -k --keepParent`, writes `.sha256`; `universal` joins the two binaries with `lipo` and bundles again; `windows` and `linux` have `if: false`; `publish` creates (or, on a re-run, updates with `--clobber`) release `vX.Y.Z` titled `vX.Y.Z` with the CHANGELOG section as notes.
- Release assets (part 9 uses these names in README Install): `Bugbell-X.Y.Z-macos-arm64.zip`, `Bugbell-X.Y.Z-macos-x86_64.zip`, `Bugbell-X.Y.Z-macos-universal.zip`, each with a `.zip.sha256`. Each zip holds `Bugbell.app`. Later: `Bugbell-X.Y.Z-windows-x86_64.zip`, `Bugbell-X.Y.Z-linux-x86_64.tar.gz`. Write the README names with the version in Cargo.toml at the time (`0.0.0` until the first release) and download links as `releases/download/vX.Y.Z/...`, so the bump rewrites them; or link to the releases page without versions.
- Contract for part 7 (`scripts/bundle-macos.sh` does not exist yet): `release.yml` calls `scripts/bundle-macos.sh <path to the release binary>` (for example `target/aarch64-apple-darwin/release/bugbell`, or the `lipo` output); the script must be executable, must not build or pick the binary itself, and must leave an ad-hoc-signed `dist/Bugbell.app` (version from Cargo.toml). The job fails with a clear error while the script is missing. If part 7 chooses another interface, update the two "Bundle Bugbell.app" steps in `release.yml`.
- First open note: part 8b's README (branch `part-8b`, line 76) says Open Anyway in System Settings, Privacy & Security, or `xattr -dr com.apple.quarantine /Applications/Bugbell.app`. That matches this build (ad hoc signed by the bundle script, not notarized, `Bugbell.app` inside the zip). Notarization is a commented step in the `macos` job naming `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD`, `DEVELOPER_ID_P12` and `DEVELOPER_ID_P12_PASSWORD`.
- README "Releasing" text for part 9, ready to paste:

  ```markdown
  ## Releasing

  Releases are made only by the Release workflow in GitHub Actions; nothing is released by hand.

  1. As you work, add a line for every user-visible change under `## [Unreleased]` in `CHANGELOG.md`, in `### Features` or `### Fixes`.
  2. Open the repository's **Actions** tab, choose **Release**, click **Run workflow** on `main` and pick `patch`, `minor` or `major`.
  3. The workflow does the rest: it bumps the version in `Cargo.toml`, turns the Unreleased section into the new version's section, commits and tags `chore(release): vX.Y.Z`, builds the macOS zips (Apple Silicon, Intel and universal, each with a SHA-256 file) and publishes the GitHub release with that CHANGELOG section as its notes.

  If a run fails after the tag was pushed, run the workflow again: it finishes the same version instead of bumping again.
  ```
- Left and checks for the advisor: merge `part-8` with the others (touches no file of parts 3, 4, 8b or 8c apart from separate lines in `AGENTS.md` and `Cargo.toml`). The first Release run is the first real test of the prepare push, the x86_64 cross build and the bundle script; it needs part 7 merged first. If `main` gets branch protection, the `github-actions[bot]` push in `prepare` needs an exception. The first run with `bump: minor` gives `0.1.0`.
- Decisions: none new. Facts F801 to F803.
- Open questions: none.

Part 8b:
- Done (2026-12-18), in worktree `worktrees/part-8b` on branch `part-8b`: commit `6a908d8 feat:[#9] add README, license, notices and architecture diagram`, pushed; CI run 50320112112 green (fmt, clippy, test; nothing Rust changed). Then, on the advisor's plan change for part 8c (from the user): commit `1f9d0c8 feat:[#9] move the diagram to site/diagram/ and link the website`, pushed; CI run 50322145369 green. No local build, so no `target/` and no `cargo clean` needed. The architecture-diagram skill was already at its local path, so no `npx`.
- What exists: `README.md` (centred logo, tagline, `resources/readme/menu-bar.svg`, a centred "Website (coming soon)" link to `https://shibbirweb.github.io/bugbell/`, the static diagram and "Open the interactive diagram" linked to `https://shibbirweb.github.io/bugbell/diagram/`, how it works, actions table matching part 4's prompt blocks, the safety check, token scopes, Settings fields, menu bar items, MCP setup and the five tools, the skill, where files live per OS from `directories` 6.0.0, privacy, Install with the first-open note, Build from source, placeholder Building and Releasing sections, license, "not affiliated" line and the Made with Slint badge). `LICENSE.md` (MIT, 2026, MD. Shibbir Ahmed). `THIRD_PARTY_NOTICES.md` (Slint Royalty-free 2.0 attribution, F05, with the badge; direct dependency table read from each crate's `Cargo.toml` in the registry, including `ureq`, `arboard` and `image` from Base; `auto-launch` 0.6.1 is not in the local registry, so it is not listed). `resources/icons/{app-icon,tray-template}.svg` (copies of `docs/plan/assets/`). `site/diagram/index.html` (file mode, 960 wide, 10 tiles, 12 arrows, 4 categories, cases "A new issue is assigned to you" and "Ask Claude what's new"; the validator prints OK with one warning, "Claude Code" looks like Title Case, kept as a product name) and `site/diagram/app-icon.svg` for its header, so the folder is self-contained for part 8c to copy. `site/index.html` is only a meta refresh to `diagram/`, a stopgap until part 8c replaces it. `resources/readme/architecture.svg` (same layout, no scripts, a white card with the legend drawn in, so it reads on GitHub's light and dark themes). `.github/workflows/pages.yml` (deploys `site/` on push to `main` when `site/**` or the workflow changes, plus manual run). `AGENTS.md` Style line now allows `LICENSE.md`, `THIRD_PARTY_NOTICES.md` and `docs/plan/`.
- Checked: both cases clicked in the browser pane and play to the last step; the README SVGs viewed as images; the private-name patterns and the em-dash find nothing in the changed files.
- GitHub Pages: enabled with the user's yes in chat (source GitHub Actions, F8b01). Nothing is deployed yet: the Pages workflow runs only once `site/` reaches `main`.
- Left and checks for the advisor and later parts:
  - Merge `part-8b`: it touches no file of parts 3, 4 or 8 apart from its own Style line in `AGENTS.md` (part 8 adds a separate rule line).
  - Part 8c (D28): `pages.yml` still uploads `site/`; part 8c changes it to build the Next.js site and copy `site/diagram/` into it at `/diagram/`, and replaces the redirect in `site/index.html`. The README already links `/diagram/` and the site root.
  - Part 9: `<!-- part 9 -->` markers in README for the exact release file names (part 8's Handoff lists them), the binary path inside the release app for `claude mcp add` (written as `/Applications/Bugbell.app/Contents/MacOS/bugbell`), and the Building and Releasing sections (part 8's Handoff has the Releasing text). Re-check `THIRD_PARTY_NOTICES.md` against the final `Cargo.lock` (marker at its end). The README's Sentry token page name ("User settings > Personal Tokens", URL `/settings/account/api/auth-tokens/`) is from memory, not checked in a live Sentry account.
- Decisions: none new. Fact F8b01.
- Files: `README.md`, `LICENSE.md`, `THIRD_PARTY_NOTICES.md`, `AGENTS.md` (one Style line), `resources/icons/{app-icon,tray-template}.svg`, `resources/readme/{architecture,menu-bar}.svg`, `site/index.html`, `site/diagram/{index.html,app-icon.svg}`, `.github/workflows/pages.yml`; `docs/plan/facts.md` (F8b01), this README (Status line, this block), `private.local.md` (the Pages domain).
- Open questions: none.

Part 3:
- Done (2026-12-18), in worktree `worktrees/part-3` on branch `part-3`: commits `5d74391 feat:[#3] add Sentry REST client for assigned issues with mock server tests` and `56ba323 fix:[#3] collapse the nested if in the Sentry test decoder` (a clippy fix found by CI; squash on merge if one commit per part is wanted), pushed. CI run 50330748574 green on `56ba323` (fmt, clippy, tests, including the 14 in `tests/sentry.rs`). Not merged, `main` untouched. No local build (D22), so `target/` never existed in the worktree and no `cargo clean` was needed. The first run (50318829748) failed three times only because GitHub never gave it a macOS arm64 runner ("job was not acquired by Runner"); deleting and re-pushing the same branch started a new run that got one.
- What exists: `SentryClient` in `src/services/sentry.rs` implements `IssueSource`. `SentryClient::new()` builds a ureq 3.6.0 `Agent` (`timeout_global` 20 s per request, `http_status_as_error(false)`, user agent `bugbell/<version>`). `fetch_assigned(settings, token)` sends `GET <sentry_base_url trimmed of a trailing slash>/api/0/organizations/<org_slug, percent-encoded>/issues/?query=is:unresolved assigned:me&statsPeriod=90d&limit=100` with `Authorization: Bearer <token>`, and follows the `rel="next"` link while it says `results="true"`, up to 5 pages (500 issues). It reuses the link's `cursor` value on its own URL instead of requesting the URL from the response, so the token never goes to a host taken from a response. The wire struct `SentryIssueJson` has `#[serde(default)]` and a lenient deserializer on every field: a missing key or an unexpected type becomes `None` (for example `count: "abc"` or `userCount: 1.5`); `id`, `count` and `userCount` accept a string or a number. An item that is not an object, or has no id, is skipped; a body that is not a JSON array is an error.
- New `AppError` variants (own lines at the end of the enum and of `Display`, after part 4's on `main`): `MissingOrgSlug` (blank org slug, no request sent), `SentryTokenRejected` (401), `SentryMissingScope` (403, message names `event:read`), `SentryOrgNotFound { org_slug }` (404), `SentryStatus { status }` (other HTTP), `SentryNetwork { message }` (connection, timeout or body read, from the ureq error text, which holds no headers), `SentryResponse { message }` (invalid JSON). None of them carries the token; the 401 and network tests check `Display` and `Debug`.
- Merge notes for the advisor: `git merge-tree` of `part-3` with `origin/main` (at `365c790`) shows one conflict, in `src/support/errors.rs`: keep both variant lists and both `Display` arm lists. Part 4's `NotSetUp` (blank org slug or no token, checked in `fetch_assignments` before the client is called) overlaps with `MissingOrgSlug`; both can stay (the client's check is only a guard), or `MissingOrgSlug` can be replaced by `NotSetUp` in a later part. `Cargo.toml` and `Cargo.lock` merge cleanly. `CHANGELOG.md` already has "Polls Sentry with your personal read-only token ..." under Unreleased, so part 3 adds no line.
- Results to carry forward: issues last seen more than 90 days ago are not returned (F302). `assigned:me` matches direct user assignment only, not team assignment (F301). ureq's default features build rustls with `aws-lc-rs` (`aws-lc-sys`, a C build; it built on the `macos-latest` runner). For Windows or Linux builds later, check that `aws-lc-sys` builds there, or switch to `native-tls` or `platform-verifier` (users behind a TLS-inspecting proxy would need the system trust store).
- Decisions: none new.
- Files: `Cargo.toml` (`ureq = "3.6.0"`), `Cargo.lock`, `src/services/sentry.rs`, `src/support/errors.rs`, `tests/sentry.rs` (mock server on `std::net::TcpListener`, no extra crate); `docs/plan/facts.md` (F301 to F305), this README (Status line, this block).
- Open questions: none.

Part 8c:
- Done (2026-12-18), in worktree `worktrees/part-8c` on branch `part-8c`, pushed: `15b4ffd feat:[#12] add the landing page in website with Next.js, shadcn/ui, Magic UI and Motion`, `6d78752 feat:[#12] add the footer wordmark`, merge of `origin/main` at `d94d464` (`4a33ca0`, a normal merge, no rebase), `6e0df67 feat:[#12] add Next.js landing page`, `46f58ba feat:[#12] make the footer wordmark a ringing bell`, `8a85382 feat:[#12] show the architecture diagram as a landing page section`, `05e246d feat:[#12] swing the footer bell with real physics`, `0957881 feat:[#12] link the diagram section from the header`, `727e2a9 feat:[#12] restyle the diagram controls to match the site`, `eaaec88 feat:[#12] add a hamburger menu for small screens`, `6373a9a feat:[#12] let touch users pan and zoom the diagram`. CI (Rust) green on the earlier commits; the Pages build on the branch (run 50332944369, `workflow_dispatch`) is green: `bun install --frozen-lockfile`, `next build` static export of `/`, `out/diagram/index.html` present, deploy skipped because the ref is not `main`.
- What exists: `website/` (Next.js 16.5.3 static export, `basePath` `/bugbell`, `trailingSlash`, React 19.3.1, Tailwind 4.3.5 via `@tailwindcss/postcss`, TypeScript 7.1.2, shadcn base-nova `Button` and `Badge` on Base UI, Magic UI `BlurFade`, `BorderBeam`, `Marquee`, `AnimatedBeam` copied as source with reduced-motion guards, Motion 15.0.3, Bun with `bun.lock`, D29). Sections: header, hero (icon that rings once, tagline, download and GitHub buttons, a mock notification and Issue card), how it works (Sentry to Bugbell to Claude Code beams, four steps with a cycling highlight, link to the interactive diagram), menu bar on light and dark bars, actions (marquee plus seven cards and the safety check card), MCP mode (copyable `claude mcp add` command, five tools), privacy, install, footer (MIT, Interactive diagram, Made with Slint, GitHub, a "not affiliated" line) ending in the giant wordmark, a ringing bell chosen by the user after several tries (gradient, ladybug, console glitch): heavy red uppercase "BUGBELL" in Geist 900 (loaded through `next/font` only for the wordmark) driven by a small physics simulation in `website/src/lib/bell-physics.ts`: a damped gravity pendulum (about 1 m long, 2 s period) with a clapper as a second pendulum whose strikes pulse the amber sound-wave arcs, the arcs as springs that the rotated B or L knocks out with momentum-conserving impulses (restitution 0.55) and a reaction force, and the mouse passing on part of its speed relative to the bell surface; it swings once on scroll into view and is still under reduced motion. Checked with a Bun script outside the repo: period 2.004 s against 2.006 s in theory, momentum conserved in a hit, at most 14.8 degrees under the 15.8 degrees of headroom. This replaces D31's cut-off edge, gradient fill and logo-in-a-letter. The architecture diagram (part 8b) is no longer a separate page: at the user's request it is a "See it run" section (`#architecture`) after How it works, rebuilt in React from the same tiles, arrows and two cases (`website/src/components/architecture/diagram-data.ts`, `sections/architecture.tsx`) in the site's colours, with a segmented case picker, Back, Play and Next buttons, a step progress bar and a numbered caption; below 768 px it sits in a frame you can drag, pinch or double-tap to zoom, with zoom and reset buttons, a hand cursor when it can move and a short hint (`architecture/diagram-viewport.tsx`). The header links to it as Diagram and folds its links into a hamburger menu below 768 px (`components/mobile-nav.tsx`, a `<details>` element, so it opens without JavaScript). `site/` and `website/public/diagram/` are removed, and the README's two diagram links now point to `https://shibbirweb.github.io/bugbell/#architecture` (edited after part 8b was merged). `.github/workflows/pages.yml` (Node 22, `oven-sh/setup-bun@v2` with Bun 1.4.2, build in `website/`, check `out/index.html`, upload `website/out/`, deploy only on `main`; also builds on pull requests and manual runs). `.gitignore` lines for `website/node_modules/`, `.next/`, `out/`, `next-env.d.ts`, `*.tsbuildinfo`.
- Checked: no-JavaScript HTML (every element Motion starts hidden carries `data-reveal`, which a `<noscript>` style and a `prefers-reduced-motion` rule show), desktop and 375 px mobile with no horizontal overflow, every local link and image uses `/bugbell` (anchors stay `#...`), the private-name patterns and the em-dash find nothing in `website/` and `pages.yml`, `tsc --noEmit` clean locally.
- Golden ratio (D30) was built and then reverted on the user's word (D32); the full diff is kept outside the repo at the session scratchpad (`golden-ratio-backup/bugbell-8c-golden-ratio.patch`, may be cleared on reboot).
- Left: the advisor merges `part-8c`; the first push to `main` deploys the site.
- Local only, not committed: `.claude/launch.json` in the worktree (dev server on port 3210, `bun run dev` with Node 22). `website/node_modules` (git-ignored) stays until the worktree is removed.
- Decisions: none new (D29, D31, D32 applied). Facts F8c01 to F8c07.
- Files: `website/**`, `.github/workflows/pages.yml`, `.gitignore`, `site/` removed; `docs/plan/facts.md` (F8c01 to F8c07), this README (Status line, this block).
- Open questions: none.

Part 6:
- Partly done (2026-12-18), in worktree `worktrees/part-6` on branch `part-6`, pushed: `2987c64 feat:[#6] add the MCP server mode, the state file lock and the Claude Code skill` and `815e8e9 fix:[#6] let the MCP handler use the stored tool router` (a clippy fix found by CI; squash on merge if one commit per part is wanted). CI run 50336511953 green (fmt, clippy, all tests: `tests/mcp.rs` 18 passed and 1 ignored, `tests/issue_state.rs` 15). No local build (D33), so no `target/` and no `cargo clean` needed. Not merged, `main` untouched.
- Left: step 8, the manual check (the user runs `list_issues` and `get_prompt` from a Claude Code session, and the tray app sees a `set_status` change). It needs part 5's CI binary artifact `bugbell-macos-arm64` and the `mcp` dispatch, so it waits for the merge. Then tick part 6.
- What exists: `AppState::with_state(data_dir, |state| ...)` in `src/models/issue.rs` takes an exclusive `File::lock` on `<data dir>/state.lock` (created if missing), loads, applies the change and saves; when the change returns an error nothing is saved. Plain `AppState::load` stays unlocked (writes are atomic renames). `src/console/mcp.rs`: `pub fn run() -> ExitCode` (stdio server; errors go to stderr as `bugbell mcp: <message>`), `pub fn serve(server, reader, writer)` (any async byte stream, used by the tests), `McpTools` (the five tools as plain functions returning `Result<_, String>` with the app's error messages; settings re-read on every call) and `BugbellServer` (the rmcp wrapper: JSON text results, failures as tool errors). Tools: `list_issues(status?: pending | snoozed | all)`, default `pending`, oldest first; `get_issue(issue_id)` (all stored fields flattened, plus `repo_path`); `check_now()` (Watcher `fetch_now` and `apply_poll`, so baselining and snooze rules are the app's; the notifier is an in-memory collector, so it returns the issues that became pending and shows no notification); `get_prompt(issue_id, action: verify | reproduce | plan | fix | open, note?)` (Watcher `prompt_preview` plus `append_note`; an unmapped project still gets a prompt, without the Repository line, since Claude works in the current session); `set_status(issue_id, status: later | ignore | handled)` (`AppState::mark` under `with_state`; `handled` uses the launch-action path of `mark`). The `repo_path` field is the mapped folder or `"unmapped"`. The Watcher's launcher in this mode always fails (`NoTerminal`) and no tool calls it; no tool returns the token or any setting. `resources/skill/SKILL.md` (name `bugbell`, generic): check_now then list_issues, a short table, ask issue and action, get_prompt, follow it with the safety check first, ask before changing folders, `set_status handled` only after the user confirms. README's MCP section already matches, and CHANGELOG already has the MCP line.
- For the advisor at merge (agreed in chat):
  - Keychain: `KeychainTokenReader` in `src/console/mcp.rs` (marked `// Temporary: replaced by services::keychain::Keychain when part 5 merges.`) reads service `bugbell`, account `sentry-token` with `keyring` and treats any keychain failure as no token. Replace `Arc::new(KeychainTokenReader)` in `serve_stdio` with part 5's `Keychain` and delete the struct.
  - Watcher: `apply_poll` and `apply_action` in `src/services/watcher.rs` now save through `AppState::with_state` (the fetch stays outside the lock; behaviour otherwise unchanged, all 20 watcher tests pass). Part 5 should not change these two functions.
  - Dispatch: add the `mcp` argument to `src/main.rs` calling `app::console::mcp::run()`, then remove `#[ignore]` from `the_binary_in_mcp_mode_writes_only_json_rpc_to_stdout` in `tests/mcp.rs` (it runs the binary with `HOME` set to a temp folder, sends `initialize` and `tools/list`, and checks every stdout line is JSON-RPC).
  - `Cargo.toml`: three new dependency lines (`rmcp`, `tokio`, `schemars`); `src/lib.rs`: `pub mod console;`. `Cargo.lock` is not updated on the branch (no local build, D33; CI resolves the new crates itself), so the first build after the merge adds rmcp, tokio and schemars to it; commit that lock change with the merge.
- Review: no tool can open a terminal (the launcher in MCP mode is `NoTerminal`, and no tool calls `apply_action`), edit Sentry (only `fetch_assigned` GETs through `SentryClient`) or reveal the token (no tool output includes settings or the secret store). Private-name patterns and the em-dash find nothing in the changed files.
- Decisions: none new. Facts F601 to F604.
- Files: `Cargo.toml`, `src/lib.rs`, `src/console/{mod,mcp}.rs`, `src/models/issue.rs`, `src/services/watcher.rs`, `resources/skill/SKILL.md`, `tests/{mcp,issue_state}.rs`; `docs/plan/facts.md` (F601 to F604), this README (Status line, this block).
- Open questions: none.

Part 5:
- Done in code (2026-12-18), on branch `part-5`, pushed: `feat:[#5] add Settings and Issue windows, tray menu, poll thread, keychain and notifications` and `a5472c1 feat:[#5] allow starting CI by hand` (`workflow_dispatch` in `ci.yml`, so a fresh run can start with `gh workflow run CI --ref <branch>` when a run is stuck without a runner). Merged by the advisor (D34). CI run 50337156699: `fmt, clippy, test` and `changelog` green on the first commit; its `build` job, and both macOS jobs of run 50346480250, were never given a macOS arm64 runner ("not acquired by Runner", 15 minutes each). Run 50349467411 (dispatched by hand): `build (macOS arm64)` green in about 6 minutes, so the release build of the app compiles and the `bugbell-macos-arm64` artifact exists; its `fmt, clippy, test` job was cancelled at 17:35, probably by the merge or the branch removal. No local build, so no `target/` and no `cargo clean` needed.
- Left (moved to part 7 by D34): step 7, the manual check with the user (token typed into Settings, Test connection, a notification, Review issues, an action, Start in terminal), and the review checks that no window opens by itself except first-run Settings and that the token never reaches stdout.
- What exists: `src/app.rs` `configure()` (real `SentryClient`, `Keychain::new()`, `DesktopNotifier::new("io.github.shibbirweb.bugbell")`, which calls `notify_rust::set_application` before any notification, and `TerminalLauncher::for_this_os()`); `src/ui/mod.rs` `run()` (windows created hidden, the poll thread started, the context in a thread local, the tray built from a zero-delay timer, Settings opened only when no token is saved); `src/ui/tray.rs` (menu: status line, Review issues, Check now, Pause or Resume, Settings, Quit Bugbell; the pending count as the tray title; `resources/icons/tray-36.png` as a macOS template icon); `src/ui/handlers/{settings,issues}.rs`; `src/jobs/check_assignments.rs` (`start_polling`, `PollCommand`, `poll_interval`); `src/actions/{settings_form,check_connection,watch_status}.rs`; `src/services/opener.rs` (opens only http and https links); `Keychain` and `DesktopNotifier` in their service files; `Watcher::pending_issues`; `AppError` `Keychain`, `InvalidSetting`, `InvalidLink`. Tests: `tests/{check_assignments,check_connection,keychain,notifier,opener,settings_form,watch_status}.rs` and two new ones in `tests/watcher.rs`. Notification text: one issue gives "1 new Sentry issue" with "<short id> <title>"; several give "<n> new Sentry issues" with the short ids. Copy prompt includes the note. Clicking a notification does nothing (D5 is met by the tray's Review issues).
- Facts: F501 (tray PNGs rendered with `sips`).
- Advisor coordination applied: `apply_poll`, `apply_action` and the imports of `src/services/watcher.rs` untouched (only a new `Watcher::pending_issues` at the end of the impl); `services::keychain::Keychain::new()` takes no arguments (service `bugbell`, account `sentry-token`) and has `Default`.
- `src/main.rs` runs the tray app with no argument and prints "unknown command" otherwise; the advisor adds the `mcp` line at merge.

Part 7b:
- Done (2026-12-19), in worktree `worktrees/part-7b` on branch `part-7b` from `main` at `81cafa1`, pushed: `e156572 feat:[#13] add Open in Claude Desktop, an Issue window empty state and a New / All assigned switch`. CI run 50366179504 green (F7b02). No local build, so no `target/` and no `cargo clean` needed. Not merged, `main` untouched. Base drift: none on `main`; `part-7` (at `56c6ca1`) touches some of the same files, and `git merge-tree --write-tree e156572 origin/part-7` merges with no conflict.
- Hands-on (F7b03): the user confirmed the empty state, the All assigned view and Open in Claude Desktop on the CI-built binary. Not tried: changing Open Claude in to Claude Desktop and seeing the primary button switch (covered only by the form tests). The download in `/tmp/bugbell-7b` was deleted and the process stopped.
- What exists: `src/services/claude_desktop.rs`: trait `DesktopLauncher { open(repo_path, prompt) }`, `ClaudeDesktop::new(DesktopOs)` / `for_this_os()` (errors with `RepoFolderMissing` before spawning; does not wait for the opener), `desktop_link(prompt, repo_path)` (`claude://code/new?q=..&folder=..`, every byte but `A-Z a-z 0-9 - . _ ~` percent-encoded, spaces as `%20`), `shorten_prompt(prompt, max_chars)` (over the limit, keeps from the safety block on and cuts the issue details before it with a "[Issue details shortened ...]" line; without the safety block it cuts the end; the link uses 13,000), `desktop_open_command(DesktopOs, link)` (`open`, `explorer` (D38), `xdg-open`). `WatcherServices` has a new field `desktop_launcher` (the MCP mode passes its `NoTerminal`, which now implements both traits). `Watcher::apply_action_in(issue_id, action, open_claude_in, edited_prompt, note, now)`; `apply_action` calls it with `Terminal`, so the terminal path and its tests are unchanged. Claude Desktop gets the prompt in the link, so no prompt file is written for it. `Watcher::assigned_issues()` and `AppState::assigned_issues()` (every record, newest `first_seen_by_app` first, ties by the higher numeric Sentry id). `IssueStatus::label()` (new, snoozed, ignored, handled). Settings: `open_claude_in: OpenClaudeIn` (`terminal` default, `claude_desktop`) with `all()` and `label()` in `config/settings.rs`; old files load as `terminal`. `actions/settings_form.rs`: `SettingsForm.open_claude_in`, `open_claude_in_labels`, `open_claude_in_index`, `open_claude_in_at`. Settings window: an "Open Claude in" combo box under Claude command. Issue window (`resources/ui/issues.slint`, handler `src/ui/handlers/issues.rs`): New and All assigned buttons above the list (the current one is primary), rows in All assigned read `<short id> (<status>)  <title>`, the window opens on New, an empty list hides the issue area and shows a message (New adds a Show all assigned button), "Start in terminal" and "Open in Claude Desktop" side by side with the one from the setting as primary, Later and Ignore on the same row, Copy prompt and Open in Sentry on a second row. After an action in All assigned the same issue stays selected. The tray count still counts only pending issues.
- README: How it works (step 4 and the first-check paragraph), Actions (the two buttons, the folder confirmation, the prompt shortening), the Settings table (Open Claude in) and the Menu bar table (Review issues). CHANGELOG: one Features line under Unreleased. Part 7's README lines (Building) and CHANGELOG line are elsewhere, so they merge cleanly.
- Left for the advisor: merge `part-7b` (any order with `part-7`). Windows and Linux openers are untested (D38). If the Issue window is open while Settings is saved, its primary button updates only on the next Review issues.
- Decisions: D38 (Windows opener `explorer`). Facts F7b01 to F7b03.
- Files: `src/services/{claude_desktop,mod,watcher}.rs`, `src/config/settings.rs`, `src/actions/settings_form.rs`, `src/models/issue.rs`, `src/app.rs`, `src/console/mcp.rs`, `src/testing.rs`, `src/ui/handlers/{issues,settings}.rs`, `resources/ui/{issues,settings}.slint`, `tests/{claude_desktop,settings,settings_form,issue_state,watcher}.rs`, `README.md`, `CHANGELOG.md`; `docs/plan/facts.md` (F7b01 to F7b03), this README (D38, Status line, this block).
- Open questions: none.

Part 7:
- Done (2026-12-19), in worktree `worktrees/part-7` on branch `part-7` from `main` at `81cafa1`, pushed: `56c6ca1 feat:[#7] bundle Bugbell.app in CI, add start at login and a smaller release build`. CI run 50358474285 green (fmt, clippy, all tests including `tests/login_item.rs`; `build (macOS arm64)` needed a re-run of the job because the first attempt never got a macOS runner). Main CI for `81cafa1` (run 50350491951) was green on its second attempt for the same reason. No local Rust build (D33, D35), so no `target/` and no `cargo clean` needed. Not merged, `main` untouched. Base drift: `main` now has part 7b (`e156572`, `576ef21`); `git merge-tree --write-tree origin/main origin/part-7` merges with no conflict.
- What exists: `[profile.release]` with `lto = true`, `codegen-units = 1`, `strip = true`, `opt-level = "s"` (binary 24.9 MB to 12.6 MB, F701, F702). `scripts/bundle-macos.sh <binary>` (part 8's contract: builds nothing, writes `dist/Bugbell.app` with `Contents/MacOS/bugbell`, `Info.plist` from `resources/macos/Info.plist` with `__VERSION__` replaced by the Cargo.toml version and checked with `plutil -lint`, `Contents/Resources/AppIcon.icns` made by `iconutil` from the committed `resources/icons/AppIcon.iconset/` (10 PNGs rendered with `sips` from `app-icon.svg`), then `codesign --force --deep --sign -` and `codesign --verify`). `Info.plist`: id `io.github.shibbirweb.bugbell`, `LSUIElement`, `NSHighResolutionCapable`, `NSAppleEventsUsageDescription` (Terminal), category developer tools. CI `build` job: runs the script, zips with `ditto`, prints sizes, uploads artifact `bugbell-macos-arm64-app` (`Bugbell.zip`, 7 days) instead of the bare binary `bugbell-macos-arm64`. Start at login (D36): `auto-launch = "0.6.1"`, `src/services/login_item.rs` (trait `LoginItem { is_enabled, set_enabled }`, `SystemLoginItem`: SMAppService on macOS, the running binary elsewhere), `src/actions/sync_login_item.rs` (changes the login item only when it differs from the setting; applies it when the state cannot be read), `AppError::LoginItem`, `FakeLoginItem` in `src/testing.rs`, `App.login_item` and `UiContext.login_item`, Settings Save calls it and keeps the window open with "Settings saved, but cannot change start at login: ..." on failure. README "Building" section (macOS app, untested Windows and Linux notes; the part 9 marker there is replaced), one CHANGELOG Features line.
- Hands-on checks on the CI-built app (commit `56c6ca1`, run from `/tmp/bugbell-part-7/app-56c6ca1`): no Dock icon (`UIElement`), menu bar icon, Settings opens on first launch, Test connection and Save with the real org, baseline of 88 issues without notifying (F705); a notification shown as from Bugbell (F706); Review issues, action, edited prompt, Start in terminal opened Claude Code in the mapped repo (F707); MCP from Claude Code with a one-off `--mcp-config` (no settings changed, the user's choice): `check_now`, `list_issues`, `get_prompt`, `set_status handled` (F708); Start at login on and off through Login Items, Open at Login (F709); idle memory 13 to 21 MB RSS, footprint 36.0M to 52.4M, 0% CPU (F710). The one unexplained exit was a menu click, Quit (F711). To make a "new" issue without touching Sentry, one record was removed from `state.json` under the state lock (with the user's yes, twice); the record came back on the next check.
- Not confirmed: the tray's own count following the MCP `set_status` change (the user did not watch the menu bar; the second app run, started after the change, listed no pending issue), and whether macOS showed the "Bugbell wants to control Terminal" prompt with the new usage text (this Mac had allowed Terminal automation before, F402). The review step "run the bundle script once more after `cargo clean`" was covered by two local dry runs with a stand-in binary and the clean CI runner.
- Left: the advisor merges `part-7` (any order with what is on `main`). The Release workflow's bundle steps now have a script to call; its first run is still the first test of the x86_64 and universal bundles. The app from this test is still running from `/tmp/bugbell-part-7/app-56c6ca1` (stdout and stderr in `/tmp/bugbell-part-7/logs/`); quit it from the menu and delete `/tmp/bugbell-part-7` when done. Its settings (`start_at_login` false, mappings as the user last saved them) and keychain token stay in the user's app data. Part 9: README Install file names and the MCP binary path (`/Applications/Bugbell.app/Contents/MacOS/bugbell`, confirmed as the binary inside the bundle).
- Decisions: D36 (start at login with SMAppService). Facts F701 to F711.
- Files: `Cargo.toml`, `Cargo.lock`, `.github/workflows/ci.yml`, `scripts/bundle-macos.sh`, `resources/macos/Info.plist`, `resources/icons/AppIcon.iconset/*.png`, `src/services/{login_item,mod}.rs`, `src/actions/{sync_login_item,mod}.rs`, `src/support/errors.rs`, `src/testing.rs`, `src/app.rs`, `src/ui/mod.rs`, `src/ui/handlers/settings.rs`, `tests/login_item.rs`, `README.md`, `CHANGELOG.md`; `docs/plan/facts.md` (F701 to F711), this README (D36, Status line, this block).
- Open questions: none.

Part 7c:
- Done (2026-12-19), in worktree `worktrees/part-7c` on branch `part-7c` (from `main` at `576ef21`, with `main` at `e8b5e09` merged in as `6ef7322`, no rebase), pushed, last commit `627ff6d`. Ten commits from `7b43490` to `627ff6d`, including CI fix-ups (the advisor squashes on merge). CI run 50382531366 green on all three jobs (fmt, clippy, every test; changelog; `build (macOS arm64)` with the `bugbell-macos-arm64-app` artifact). No local build, so no `target/` and no `cargo clean` needed. `main` untouched.
- Hands-on (D45, the user clicked, the session read the files): passed (F7c04). The run found a real bug: Save, Reset and Delete acted on the list's selected row number instead of the template the form showed (F7c02, F7c03), fixed in `627ff6d`. Not tried: Open in Claude Desktop with a template (the Watcher tests cover it). The test app was stopped; its download is in the session scratchpad only.
- What exists: `src/config/templates.rs` (`PromptTemplate { id, name, body, include_safety_check, builtin }`, a missing switch means on; `Templates` in `templates.json` in the config folder: missing file gives the five built-ins, invalid file is an error and never rewritten, built-ins first in action order, a missing built-in comes back, blank or repeated ids dropped; `find`, `add` (`custom-<n>`, never reusing a lower number while a higher exists), `update` (blank name or text refused), `reset` (built-ins only), `delete` (user templates only)). `Action::template_id` (verify, reproduce, plan, fix, open). `src/actions/build_prompt.rs`: `render`, `render_for_editing` (keeps `{note}` for the Issue window), `placeholders()` (the one list: 14 names with meanings), `unknown_placeholders`, `preview_issue`, `preview_repo_path`, `preview_note`, `preview_value`; `build_prompt(action, ..)` now renders the built-in template, giving exactly the old prompts (F7c01, D40). `append_note` puts the note at `{note}` or at the end as before. `src/actions/template_form.rs`: `preview_template`, `variable_rows`, `placeholder_warning`. `take_issue_action` takes an `Option<&PromptTemplate>` (None for Later and Ignore). Watcher: `templates`, `update_templates`, `apply_template_in`, `template_preview`; `apply_action_in` and `prompt_preview` use the saved built-in of a launch action. `AppError::UnknownTemplate` (placed after `UnknownIssue`). MCP: `get_prompt` takes a template id in `action`, new `list_templates` (six tools; `PromptAction` removed). UI: `resources/ui/templates.slint` (list, name, prompt text, safety switch, unknown-name warning, variables panel with click to copy, preview with the sample issue, Reset to default, Delete, Close, Save; `shown-template-id` drives Save, Reset and Delete), `src/ui/handlers/templates.rs` (re-reads `templates.json` on open and before every change), tray item "Prompt templates...", a "Prompt templates..." button in Settings (only `open-templates` lines, apart from the start-at-login lines), the Issue window's Action list shows every template. `ui::install(context)` (wires the windows; used by `run` and the window test). `app::configure` loads templates and reports an unreadable file like settings. Dev-dependency `i-slint-backend-testing` 1.19.1.
- Tests: `tests/templates.rs` (21), `tests/templates_window.rs` (1, the real window and handlers through its callbacks), new cases in `tests/prompts.rs` (exact old prompts), `tests/mcp.rs` (24), `tests/watcher.rs` (35).
- Docs: README (Prompt templates section with the placeholder table, the variables panel and the sample template, Menu bar row, MCP tools, files table), CHANGELOG (one Features line), `resources/skill/SKILL.md` (`list_templates`, template ids, the placeholders with `{details}` and `{safety}`).
- For 7d: the variables list cuts its last visible row in half (`{events}` in the user's screenshot); show whole rows or make it a little taller.
- Left for the advisor: merge `part-7c` (squash). Expect small merges with 7e and 7d in the Settings and Issue windows. The Templates window has no accessibility for the testing backend (F7c03), so 7d's polish can't be tested through accessible labels either.
- Decisions: D40 (the `{details}` and `{safety}` placeholders). D43 to D45 were the advisor's. Facts F7c01 to F7c04.
- Files: `Cargo.toml`, `Cargo.lock`, `src/config/{templates,mod}.rs`, `src/actions/{build_prompt,take_issue_action,template_form,mod}.rs`, `src/services/watcher.rs`, `src/support/{action,errors}.rs`, `src/console/mcp.rs`, `src/app.rs`, `src/ui/{mod,tray}.rs`, `src/ui/handlers/{issues,settings,templates,mod}.rs`, `resources/ui/{app,issues,settings,templates}.slint`, `resources/skill/SKILL.md`, `tests/{templates,templates_window,prompts,mcp,watcher}.rs`, `README.md`, `CHANGELOG.md`; `docs/plan/facts.md` (F7c01 to F7c04), this README (D40, Status line, this block).
- Open questions: none.

Part 7e:
- Done (2026-12-19), in worktree `worktrees/part-7e` on branch `part-7e` from `main` at `9451ca1`, pushed: `1bd0880 feat:[#16] list issues a page at a time with Show more and an Issues per load setting`. CI run 50392373718 green on all three jobs (fmt, clippy, every test; changelog; `build (macOS arm64)` with the `bugbell-macos-arm64-app` artifact). No local build, so no `target/` and no `cargo clean` needed. Not merged, `main` untouched.
- Hands-on (D45, the user clicked, the session read the files): passed (F7e01). Not tried by hand: the New view with more than one page (no pending issues in the user's state; the window test covers it) and Later or Ignore while paged (window test).
- What exists: `Settings.issues_per_load: u32` (default 10; an older `settings.json` loads as 10; `Settings::load` and `save` keep it within 5 to 100 through `clamp_issues_per_load`); `SettingsForm.issues_per_load: i32` (clamped in `settings_from_form`); Settings window: "Issues per load" SpinBox (5 to 100) under "Later snoozes for (minutes)". `src/actions/page_issue_list.rs`: `IssuePage { shown_count, left_count }`, `issue_page(issue_count, shown_limit)`, `next_shown_limit(shown_count, issues_per_load)`, `show_more_text(page)` ("Show more (N left)", empty when nothing is left). `UiContext.shown_limit: Cell<usize>`; `listed_issues` now holds only the shown rows, so `listed_issue` maps row numbers to the shown slice; the tray count is still counted over the whole view before cutting. Issue window: `show-more-text` and `show-more` callback, the button under the list shows only when issues are left. Opening the window and switching view reset the limit to the setting; Show more adds one load and keeps the selected issue; reload after an action keeps the limit and the selection when still shown.
- Untouched: `fetch_assigned`, `reconcile`, `src/services/watcher.rs`, `src/jobs/`, `src/console/mcp.rs` (no diff from `9451ca1`).
- Tests: `tests/page_issue_list.rs` (6: first page, next page, shorter last page, empty list, one exact load, shrunken list), `tests/issue_window.rs` (1, the real Issue window and handlers over 25 pending issues: Show more, selection kept, Later, view switch, a smaller setting), new cases in `tests/settings.rs` (default, older file, clamping on load and save) and `tests/settings_form.rs` (clamping, default).
- Docs: README (How it works paragraph, Settings table row), CHANGELOG (one Features line); this README's File formats example gained `issues_per_load` (and the missing `open_claude_in` line from 7b).
- For 7d: style the Show more button and the Issues per load field with the rest. The first Save in the hands-on check left Settings open with a message the user did not read out and wrote nothing; a second Save worked. Cause unknown; if 7d sees Settings stay open after Save, read the status line.
- Left for the advisor: merge `part-7e`. The test app the session started may still be running from the session scratchpad (the user quits it from the menu). The user's `settings.json` now has `issues_per_load` 7; set it back in Settings if wanted.
- Decisions: none new. Facts F7e01.
- Files: `src/config/settings.rs`, `src/actions/{settings_form,page_issue_list,mod}.rs`, `src/ui/mod.rs`, `src/ui/handlers/{issues,settings}.rs`, `resources/ui/{issues,settings}.slint`, `tests/{page_issue_list,issue_window,settings,settings_form,templates_window}.rs`, `README.md`, `CHANGELOG.md`; `docs/plan/facts.md` (F7e01), this README (File formats, Status line, this block).
- Open questions: none.

Part 7d:
- Dropped on 2026-12-23 (D47), not merged. Was on branch `part-7d` from `main` at `69b3f2e`, head `bb929ef`; two hands-on checks were still open (the tray menu's look, Escape closing Settings) and move to part 7h.
- User choices (2026-12-19): Slint's Cupertino style on macOS (Fluent stays on Windows and Linux); primary buttons in the system accent colour (std `Button` with `primary`), not a custom brand-red button; level, events and users stored per issue so the Issue header can show them; Slint's prebuilt `slint-viewer` and `slint-compiler` 1.19.1 in the session scratchpad for `--check` and `--screenshot` previews (no Rust build).
- Step 1 change list (before editing):
  - Shared: `resources/ui/theme.slint` with a spacing scale (4, 8, 12, 16, 24), font sizes (11, 13, 15, 20), radii (6, 10), brand colours, light and dark colours from `Palette` (sidebar, card, separator, secondary text, success, warning, error), and small parts: section box with a title, right-aligned form label, status line with an icon and colour, badge, sidebar row.
  - Settings: sections Sentry (URL, organization, token with Remove, Test connection with its result as an icon and colour), Checking (interval, snooze, issues per load), Claude (open in, command, Prompt templates button), Projects (labelled editor, example placeholder, inline check of the lines while typing), General (start at login). One right-aligned label column. Cancel and Save bottom right, Save primary. Return saves from a one-line field, Escape cancels. Errors in red with an icon above the buttons, so a refused Save can't be missed.
  - Issue window: sidebar with a segmented New / All assigned switch, rows with short id, status badge, title (two lines at most) and project, a quiet full-width Show more; header with title, short id, project, level, events, users and an Open in Sentry link; Action, prompt and note grouped; primary start button by the setting, the other secondary, Later and Ignore quiet; empty state with the logo and a short message. Escape closes.
  - Templates: same sidebar pattern with a Built-in or Custom tag, monospace prompt text, variables as whole rows (no half row) that copy on click, preview in a framed panel. Escape closes.
  - Tray: status line, Review issues with the new count, Check now, Pause, Prompt templates..., Settings..., Quit Bugbell.
  - Window sizes: preferred and minimum sizes per window.
- First Save in Settings (7e): every Save exit that shows a message without writing `settings.json` is a form check (Sentry URL, Claude command, Projects lines) or a file write error; all depend only on the form, so no code path fails once and then works with the same form. 7e's transcript shows the user was asked for 25 and ended at 7, so the form changed between the two Saves. Most likely a refused Projects line or another check whose message was plain text and easy to miss. Fixed by making refusals visible (red, icon) and checking Projects lines while typing.
