# Part 8b: README, license and diagram

## Goal

The public face of the repository, written while the code parts run: the README with the logo header, `LICENSE.md`, `THIRD_PARTY_NOTICES.md`, the logo SVGs in `resources/icons/`, and the user-facing architecture diagram (interactive page plus static SVG) with its GitHub Pages workflow. No Rust code. Part 9 later fills in the final install file names and screenshots, and runs the end-to-end checks.

## Read first

- `README.md` (Rules, Decisions D13, D15, D24, D25, D27).
- `AGENTS.md` in the repository (layout and rules), and the part files 3 to 7 only for the user-visible behavior they describe (Goal and Done when sections).
- `docs/plan/assets/app-icon.svg` and `tray-template.svg`.

## Known facts

- The repository is public at `shibbirweb/bugbell`; GitHub Pages is not enabled yet (2026-12-18).
- Slint is used under its Royalty-free 2.0 license, which asks for attribution (F05).
- Copyright holder for LICENSE: `MD. Shibbir Ahmed`, the repository's commit author (D20).

## Steps

1. Copy `docs/plan/assets/app-icon.svg` and `tray-template.svg` into `resources/icons/` (SVG only; part 5 renders the PNGs). If part 5 already added them, keep its copies.
2. Write `README.md`, generic names only:
   - centred header: `resources/icons/app-icon.svg` at about 128 px, the name Bugbell, and the tagline "Rings when a Sentry issue lands on you, then hands it to Claude Code.";
   - "How it looks": the menu bar icon on a light and a dark bar (an inline SVG or `resources/readme/menu-bar.svg`), with a note that a screenshot comes with the first release;
   - the architecture picture `resources/readme/architecture.svg` with the link "Open the interactive diagram" to `https://shibbirweb.github.io/bugbell/`;
   - what it does; the actions (Verify it's real, Reproduce locally, Investigate and plan, Fix it, Just open a session, Later, Ignore) and the safety check every prompt starts with; the Sentry personal token and its read scopes (Issue and Event, Project, Organization); Settings fields with a placeholder mapping (`web-backend = /path/to/repo`); the MCP mode and how to add it to Claude Code; the skill in `resources/skill/`; where files live; privacy (read-only API, token only in the keychain); pause and quit;
   - an "Install" section with a placeholder line "Download the zip for your Mac from the latest GitHub release" (part 9 adds the exact file names), the macOS first-open note (D14), and "Build from source" (`cargo build --release`);
   - "Releasing" and "Building" sections only as short placeholders if parts 7 and 8 have not written them yet; leave a `<!-- part 9 -->` marker where part 9 fills in;
   - license line and the Slint attribution ("Made with Slint").
3. `LICENSE.md`: MIT, `Copyright (c) 2026 MD. Shibbir Ahmed`.
4. `THIRD_PARTY_NOTICES.md`: Slint's Royalty-free 2.0 attribution (F05) and a list of the direct dependencies with their licenses, read from each crate's `Cargo.toml` in `~/.cargo/registry/src/` (no build needed). Part 9 re-checks it against the final `Cargo.lock`.
5. Diagram (D24) with the architecture-diagram skill (install with `npx @shibbirweb/architecture-diagram-skill`; local path in `private.local.md`), generic names only. It shows how Bugbell helps: Sentry assigns an issue, Bugbell notices and notifies, you pick an action, Claude Code starts in the right repo; and the second path, a Claude session asking Bugbell through MCP.
   - Interactive version in file mode: `site/index.html` with two clickable cases ("A new issue is assigned to you", "Ask Claude what's new"). Run the skill's validator until it prints `OK`.
   - Static version: `resources/readme/architecture.svg`, the same layout without scripts.
   - `.github/workflows/pages.yml`: deploy `site/` to GitHub Pages on push to `main` (current major versions of the official Pages actions, read from their READMEs).
   - Enabling Pages on the repository (source: GitHub Actions) is a repository setting: ask the user in chat, and only on a yes run `gh api -X POST repos/shibbirweb/bugbell/pages -f build_type=workflow`.
6. In `AGENTS.md`, change the Style line "No documentation files beyond README, CHANGELOG, AGENTS and CLAUDE." to also allow `LICENSE.md`, `THIRD_PARTY_NOTICES.md` and the build plan in `docs/plan/`.
7. Check the README locally by reading it once top to bottom as a new visitor. Grep everything you wrote for the patterns in `private.local.md` ("Must not appear"); nothing may match.
8. Commit as `feat:[#9] add README, license, notices and architecture diagram`, push your branch, and confirm CI is green (it runs the Rust checks only; nothing here should change them).

## Done when

- `README.md`, `LICENSE.md`, `THIRD_PARTY_NOTICES.md`, `resources/icons/*.svg`, `resources/readme/architecture.svg`, `site/index.html` and `.github/workflows/pages.yml` exist on the branch.
- The README opens with the logo, tagline and menu bar icon, and links to the interactive diagram.
- `site/index.html` passes the diagram validator.
- The private-name grep finds nothing, and CI is green on the branch.

## Review before ending

- Open `site/index.html` in a browser once (or read it) and click both cases.
- Tick this part in README Status and add your `Part 8b:` block to Handoff.
