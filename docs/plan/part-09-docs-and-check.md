# Part 9: docs and check

## Goal

The app's README and a final end-to-end check of everything, recorded in `checks.md`. It ends with the user's one full test, just before the first release (D52). Nothing new is built here; fixes for small failures are allowed, larger ones become an Open question.

## Read first

- `README.md` (all of it).
- `facts.md`.
- the repository file list (`ls -R src resources scripts tests`), not every file.

## Known facts

- Everything the earlier parts recorded in `facts.md`.

## Steps

1. Finish `README.md` (part 8b wrote it): fill the `<!-- part 9 -->` markers, put the exact release file names from `release.yml` in Install, replace the menu bar placeholder with a real screenshot of the tray and Issue window if part 5 or 7 took one, and make Building and Releasing match what parts 7 and 8 wrote. Re-check `THIRD_PARTY_NOTICES.md` against the final `Cargo.lock`. Bring `AGENTS.md` up to date with the final layout, commands and rules (`CLAUDE.md` stays only `@AGENTS.md`).
2. Confirm the interactive diagram is live on GitHub Pages (if the user enabled it in part 8b) and that it still matches the finished app; adjust `site/index.html` and `resources/readme/architecture.svg` together if not, and re-run the diagram validator.
3. Push the branch and read GitHub Actions (D22): `cargo fmt --check`, clippy and tests must be green there; no local cargo build. Record each as a row in `checks.md`.
4. Grep the repository for every pattern in `private.local.md` (section "Must not appear") and for `Bearer [A-Za-z0-9]`, excluding `target/`, `worktrees/` and `private.local.md` itself; nothing may match except the D9 identifier. Record as a row.
5. Last step, once everything above is done and CI is green: the one full test with the user before the first release (D45, D52). Back up `settings.json`, `state.json` and `templates.json` first, use the CI-built app from the final commit, give one short step at a time, and check the saved files yourself. Say beforehand which steps act on real issues or open Claude Code. Fix what fails, get CI green and repeat the failed step. Check yourself what needs no clicks. Record each as a row:
   - every open hands-on item in the `Part 7h:` Handoff block, including the look of all three windows and the tray menu in light and dark mode, which the user has to approve;
   - size and memory of the final app, measured as in F7g07;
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

## Done when

- `checks.md` has a row for every check in steps 3 to 5, each pass or with a note.
- README, LICENSE.md, AGENTS.md and CLAUDE.md exist in the app folder, and the README opens with the logo, tagline and menu bar icon.
- `site/index.html` passes the diagram validator, the README shows `architecture.svg` and links to the interactive page (live once the user approved Pages).
- The user went through the full test and approved the look. The first release is theirs to start (D23).
- Open questions in README Handoff list anything that failed and was not fixed.

## Review before ending

- Re-read the app README as a new user and confirm the setup steps work in order.
- Tick this part in README Status and rewrite README Handoff.
