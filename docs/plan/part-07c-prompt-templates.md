# Part 7c: prompt templates

## Goal

Let the user define the prompt Bugbell sends (D39): the five built-in actions become editable templates that can be reset to their defaults, the user can add their own named templates, and every template uses placeholders filled from the issue. A typical user template is just the Sentry link plus instructions, so Claude fetches the issue through the user's own Sentry MCP. Packaging stays with part 7.

## Read first

- `README.md` (Rules, Decisions D4, D6, D33, D37, D39).
- The `Part 4:`, `Part 5:`, `Part 6:` and `Part 7b:` Handoff blocks.
- `src/actions/build_prompt.rs`, `src/services/watcher.rs`, `src/actions/take_issue_action.rs`, `src/ui/handlers/issues.rs`, `src/ui/tray.rs`, `resources/ui/issues.slint`, `src/console/mcp.rs` (the `get_prompt` tool), `resources/skill/SKILL.md`.

## Known facts

- User decisions (2026-12-19): built-ins become editable and resettable, plus the user's own templates, all in the Action list; the safety check is added automatically, with an "Include safety check" switch per template, on by default.
- The user's own habit: paste the Sentry issue link into Claude Code, and Claude reads it with the Sentry MCP.
- Part 7 runs at the same time on `part-7` and owns `ci.yml`, `scripts/`, `resources/macos/`, the icon set, `[profile.release]`, the login item files and the start-at-login lines in the Settings handler. Don't touch them.

## Steps

1. Template model in `src/config/templates.rs`: `PromptTemplate { id, name, body, include_safety_check, builtin }` and a `Templates` list stored in its own `templates.json` in the config folder (not inside `settings.json`, so part 7's Settings work is untouched). Missing file means the five built-ins with today's exact texts turned into template bodies; an invalid file is an error and is never overwritten. Load and save like `Settings`, with `#[serde(default)]` on every field.
2. Placeholders, filled by a pure `render(template, issue, repo_path, note) -> String` in `src/actions/build_prompt.rs`: `{link}` (permalink), `{short_id}`, `{title}`, `{project}`, `{repo}`, `{culprit}`, `{level}`, `{events}`, `{users}`, `{first_seen}`, `{last_seen}`, `{note}`. A missing value becomes empty. An unknown `{name}` stays as written, and the editor shows a warning listing it. When `include_safety_check` is on, the safety block goes first, as today. The issue header that built-ins show today becomes part of their bodies, so user templates can leave it out.
3. Built-ins: same ids as the `Action` values (verify, reproduce, plan, fix, open), editable, with "Reset to default" per built-in; they cannot be deleted. User templates: add, rename, edit, delete. Later and Ignore stay buttons, not templates.
4. Templates window, `resources/ui/templates.slint` with glue in `src/ui/handlers/templates.rs`: a list on the left; name, body (large text area), "Include safety check" checkbox, a placeholder cheat sheet, and a live preview filled from a sample issue on the right; Save, Reset to default (built-ins), Delete (user templates), Add template. Open it from a "Prompt templates..." tray menu item and from a button in Settings. If you must add the Settings button, keep your lines apart from part 7's start-at-login lines.
4b. Variables panel (D43, user 2026-12-19): replace the one-line placeholder text with a list, one row per placeholder, in three columns: the placeholder (`{link}`), what it means in plain words, and its value for the sample issue the preview uses (for example `{events}`: how many times the error happened: `1,284`). Long values are cut with an ellipsis. Clicking a row copies the placeholder to the clipboard and says "Copied {link}" in the status line. Keep the live preview below it, titled "Preview with a sample issue", and make the sample issue realistic and generic (a made-up project such as `web-backend`, never a real org or project name). The list of placeholders, meanings and sample values comes from one place in `src/actions/build_prompt.rs`, so the panel, the preview and the tests can't drift apart. Test that every placeholder `render` knows has a row.
5. Issue window: the Action list shows every template in order (built-ins first, then the user's), and the prompt box previews the chosen template for the selected issue. `Watcher` uses templates instead of the fixed texts. The terminal and Claude Desktop buttons work the same with any template.
6. MCP: `get_prompt` accepts a template id (built-in ids still work), and a new `list_templates` tool returns ids and names. Update `resources/skill/SKILL.md` to mention both.
7. Tests: rendering each placeholder, a missing value, an unknown placeholder, the safety switch on and off, built-in defaults matching today's texts, reset, store round trip and an invalid file, the Action list order, and the MCP tools. Add a sample user template to the README, for example:

   ```
   {link}

   Check this Sentry issue with the Sentry MCP, find the root cause in this repo, and tell me before you change anything.
   ```

8. Commit as `feat:[#14] <summary>` on `part-7c`, push, and get CI green (no local builds, D33). Yourself, on the CI-built app (D44): create that sample template, pick it for an issue, check the prompt shows the link and the safety check, open it in the terminal or Claude Desktop, then reset a built-in. Record results as facts F7c01 onward.

## Done when

- CI is green on `part-7c`, with the tests from step 7.
- The user created a template and used it on a real issue in the CI-built app, or the facts say what failed.
- README, CHANGELOG and the skill mention templates and placeholders.

## Review before ending

- Check that the built-in templates give exactly today's prompts, by comparing test output.
- Tick this part in README Status and add your `Part 7c:` block to Handoff.
