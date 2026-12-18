# Part 8: release workflow

## Goal

A GitHub Actions release workflow in the app repo that builds the macOS app for Apple Silicon and Intel and attaches it to a GitHub release. Windows and Linux jobs are written but switched off, to turn on later. The user creates the GitHub repo, pushes and runs the workflow; this part never pushes.

## Read first

- `README.md` (Rules, Decisions D9, D13, D14).
- `facts.md` (part 7 bundle facts).
- `scripts/bundle-macos.sh`, `Cargo.toml`.

## Known facts

- The user's other published tools release from a "Run workflow" button on a `release` workflow (for example `architecture-diagram-skill`, per the workspace `CLAUDE.md`, 2026-12-18).
- Unverified, to check in this part: current GitHub-hosted runner labels for macOS arm64 and x86_64, and the current major versions of `actions/checkout`, `actions/upload-artifact`, `dtolnay/rust-toolchain` and the release action used (read each action's README).

## Steps

1. The folder is already a git repository (D20). Confirm `git -C bugbell config user.email` is the personal address and that nothing has been pushed; the workflows do nothing until the user creates the GitHub repo and pushes.
2. `.github/workflows/ci.yml` exists since D22 (fmt, clippy, tests on `macos-latest` for every branch). Add Linux and Windows test jobs to it, commented out until the later rollout, and keep its cache settings.
3. `.github/workflows/release.yml` (D23), `workflow_dispatch` only, with a `bump` input (`patch`, `minor`, `major`). Nothing is released by hand. In order:
   - prepare job: read the version from `Cargo.toml`, compute the next one from `bump`; fail if `CHANGELOG.md` has no `## [Unreleased]` section or it is empty; set the new version in `Cargo.toml` and refresh `Cargo.lock` (`cargo update --workspace` or `cargo metadata`, no extra tools); rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` and add a fresh empty `## [Unreleased]` above it; update the version shown in the app `README.md` install section (download file names), if any; commit as `github-actions[bot]` with `chore(release): vX.Y.Z`, tag `vX.Y.Z`, push `main` and the tag (`permissions: contents: write`);
   - a small script in `.github/scripts/changelog-section.sh` (or `.py`, no extra dependencies) that prints one version's CHANGELOG section and checks the format; the prepare job and CI both run its check;
   - macOS build job on the tag, matrix `aarch64-apple-darwin` and `x86_64-apple-darwin`: build release, run `scripts/bundle-macos.sh`, zip the `.app` with `ditto -c -k --keepParent`, name `Bugbell-<version>-macos-<arch>.zip`, plus a SHA-256 file;
   - optional universal job: `lipo` the two binaries into one `.app` (`Bugbell-<version>-macos-universal.zip`);
   - Windows and Linux jobs present with `if: false` and a comment saying what turns them on (Windows: zip of the `.exe`; Linux: `.tar.gz` and later AppImage or `.deb`);
   - publish job: create the GitHub release `vX.Y.Z` titled `vX.Y.Z`, with that version's CHANGELOG section as the release notes (from the script above), and upload all files.
   - Re-running after a failure must be safe: skip the bump if tag `vX.Y.Z` already exists and the version already matches, then finish the build and release.
4. Signing: ad hoc only (D14). Part 8b writes the README "First open on macOS" note; check its wording matches your build in your Handoff block. The note: right click, Open, or `xattr -dr com.apple.quarantine <app>`. Leave a commented `notarize` step with the secrets it would need (`APPLE_ID`, team id, app password, Developer ID certificate) for later.
5. `CHANGELOG.md` in Keep a Changelog style with `## [Unreleased]` and `### Features` / `### Fixes` lists describing what parts 1 to 7 built; version `0.0.0` in `Cargo.toml` (change only the `version` line; parts 3 and 4 edit the dependency lines), so the first Release run with `bump: minor` produces `0.1.0`. Add to the app `AGENTS.md`: every user-visible change adds a line under `## [Unreleased]`.
6. Validate the workflow YAML locally (`ruby -ryaml -e 'YAML.load_file(ARGV[0])'` or `python3 -c 'import yaml'` if available; otherwise state it was not validated). If `actionlint` is installed, run it; do not install it unasked.
7. Do not edit `README.md` (part 8b owns it while you run; D27). Put the "Releasing" text for the README in your Handoff block instead, ready to paste: add lines under `## [Unreleased]` in `CHANGELOG.md` as you work, then open Actions, run the Release workflow and pick `patch`, `minor` or `major`; the workflow does the rest. Part 9 copies it into the README.

## Done when

- `ci.yml` and `release.yml` exist, parse as YAML, and only the macOS jobs are active.
- The changelog script prints the Unreleased section and its check passes in CI on the pushed branch.
- Your Handoff block has the README "Releasing" text, and `README.md` is untouched on your branch.
- Nothing was pushed and no release was created.

## Review before ending

- Re-read `release.yml` against step 3 and confirm the asset names match what README "Install" will say in part 9.
- Tick this part in README Status and rewrite README Handoff.
