# Part 9: docs and check

## Goal

The app's README and a final end-to-end check of everything, recorded in `checks.md`. Nothing new is built here; fixes for small failures are allowed, larger ones become an Open question.

## Read first

- `README.md` (all of it).
- `facts.md`.
- the repository file list (`ls -R src resources scripts tests`), not every file.

## Known facts

- Everything the earlier parts recorded in `facts.md`.

## Steps

1. Write `README.md`. Open it with the logo (D25): a centred header with `resources/icons/app-icon.svg` (about 128 px), the name Bugbell and a one-line tagline such as "Rings when a Sentry issue lands on you, then hands it to Claude Code." Right under it, a short "How it looks" line with the menu bar icon (`tray-template.svg`, shown on a light and a dark bar, or a real screenshot of the tray and Issue window from part 5 or 7) so people see what to look for in the menu bar. Then: what it does, install from the GitHub release (asset names from `release.yml`, the macOS first-open note from part 8), the MCP server mode and how to add it to Claude Code, how to install the skill, the Sentry personal token and its scopes (Issue and Event, Project, Organization; all read), install and build, Settings fields with a placeholder mapping example, what each action does, the safety check in every prompt, where files live, privacy (read-only API, token only in the keychain), and how to quit or pause. Generic names only. Add `LICENSE.md` (MIT, copyright the user's name as on their other published tools; ask if unsure) and `THIRD_PARTY_NOTICES.md` (Slint attribution per D15 and the licenses of bundled crates, from `cargo metadata`). Bring `AGENTS.md` up to date with the final layout, commands and rules (part 2 created it; `CLAUDE.md` stays only `@AGENTS.md`).
2. Architecture diagram for users (D24), with the architecture-diagram skill (install with `npx @shibbirweb/architecture-diagram-skill`; local path in `private.local.md`), generic names only, showing how Bugbell helps: Sentry assigns an issue, Bugbell notices and notifies, you pick an action, Claude Code starts in the right repo; and the second path, a Claude session asking Bugbell through MCP.
   - Interactive version in file mode: `site/index.html` with two clickable cases ("A new issue is assigned to you", "Ask Claude what's new"), published on GitHub Pages by a small `.github/workflows/pages.yml` that deploys `site/` on push to `main`. Enabling Pages on the repo (Settings, Pages, source GitHub Actions) is a repo setting change: ask the user before doing it with `gh api`.
   - Static version for the README itself (GitHub strips scripts from READMEs): `resources/readme/architecture.svg` exported from the same diagram, embedded near the top of `README.md` with a link under it: "Open the interactive diagram" to the Pages URL.
   - Run the skill's validator on the HTML until it prints `OK`.
3. Push the branch and read GitHub Actions (D22): `cargo fmt --check`, clippy and tests must be green there; no local cargo build. Record each as a row in `checks.md`.
4. With the user, run these end-to-end checks on the bundled app and record each as a row:
   - first launch opens Settings; token saved to keychain (check with `security find-generic-password -s bugbell` without `-w`, so the value is not printed);
   - Test connection shows the assigned issue count;
   - first poll baselines without notifying;
   - a newly assigned issue notifies once and shows in the tray count;
   - Later hides it and it returns after the snooze;
   - Ignore removes it for good;
   - each launch action opens Claude Code in the mapped repo with the right prompt, and the safety block stops before branch changes when the repo has uncommitted work;
   - unmapped project shows the clear error;
   - Pause stops polling (no network calls) and Resume restarts;
   - wrong token shows the 401 message; wrong org slug shows the 404 message;
   - Quit exits cleanly.
   - MCP: `list_issues`, `get_prompt` and `set_status` work from a Claude Code session, and the tray app shows the change.
5. Grep the repository for every pattern in `private.local.md` (section "Must not appear") and for `Bearer [A-Za-z0-9]`, excluding `target/`, `worktrees/` and `private.local.md` itself; nothing may match except the D9 identifier. Record as a row.

## Done when

- `checks.md` has a row for every check in steps 3 to 5, each pass or with a note.
- README, LICENSE.md, AGENTS.md and CLAUDE.md exist in the app folder, and the README opens with the logo, tagline and menu bar icon.
- `site/index.html` passes the diagram validator, the README shows `architecture.svg` and links to the interactive page (live once the user approved Pages).
- Open questions in README Handoff list anything that failed and was not fixed.

## Review before ending

- Re-read the app README as a new user and confirm the setup steps work in order.
- Tick this part in README Status and rewrite README Handoff.
