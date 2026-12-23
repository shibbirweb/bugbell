# Part 10: Windows and Linux, and the release setup

## Goal

Bugbell builds, passes its tests and is packaged on Windows and Linux (x86_64), and the Release workflow publishes both next to the macOS files (D70). The first release, 0.1.0, follows as soon as this is merged.

## Read first

- `README.md` (Rules, Decisions D13, D14, D23, D36, D38, D53, D67, D70; the `Part 7m:` Handoff block).
- `facts.md`: F7m02 (notification clicks on Linux and Windows were never compiled), F03 and F10 to F13 (tray).
- `.github/workflows/{ci,release}.yml`, `Cargo.toml`, `scripts/bundle-macos.sh`.
- Every place that depends on the system: `git grep -n -E 'target_os|cfg!?\(' -- src`, then `src/ui/{mod,tray}.rs`, `src/services/{notifier,terminal,claude_desktop,opener,login_item,keychain}.rs`, `src/main.rs`.

## Known facts

Checked on 2026-12-24 on `main` at `2cc4fbb`.

- Neither system was ever compiled. Both have jobs that are switched off: comments in `ci.yml`, `if: false` in `release.yml`.
- `tray-icon` is used without its default features. On Linux it needs GTK and an appindicator library, a GTK main loop, and the icon must live on the thread of that loop; GPUI runs no GTK loop. Read the crate's own notes and examples for 0.28.0 first. On Windows it needs a message loop on its thread, which GPUI's main thread has.
- `src/main.rs` starts either the app or `bugbell mcp`, which talks over standard input and output. A Windows app without a console window must still answer over redirected pipes.
- `resources/icons/` has PNG and SVG files, but no `.ico` for Windows and no Linux desktop file.
- GPUI on Linux needs system packages of its own; its site lists them (https://gpui.rs/docs/installation/).
- Ubuntu and Windows runners at GitHub are not scarce.

## Steps

1. CI: turn on a Linux and a Windows job that run clippy, all tests and a release build, on `ubuntu-latest` and `windows-latest`. While you iterate, run only these two for your branch, so that no Mac runner is used; turn the Mac jobs on again before you hand over. Keep `fail-fast` off.
2. Make it compile and pass on both. Fix the code, not the tests; a test that is only true on macOS gets a condition with the reason. Paths, line endings, file locks, the keychain and the home folder are likely spots. Tests must never touch a real keychain or show a real notification.
3. Linux: run the tray on its own thread with a GTK loop, and pass menu clicks and state changes through channels, as the macOS side does. If no tray can be shown (some desktops have none), the app must stay usable: open the Issue window at start and say why.
4. Windows: no console window for the app, while `bugbell mcp` still works over pipes, with a test that starts the real binary and lists the tools. Put the app icon and the version into the `.exe`. Make sure that notifications carry the app's name.
5. Look at every system-specific path once: the terminal launch (Windows Terminal or cmd; the Linux terminals), Claude Desktop, opening links, start at login, the shortcuts, and what the README says about each. The prompt reaches the terminal without any part of it being run as a command: test this for both systems with quotes, `%`, `^`, `&`, `$` and backticks.
6. Smoke test in CI on both: start the built app (on Linux under a virtual display), see that it runs for ten seconds without a crash, and that `bugbell mcp` answers. It must use an empty config folder and no token.
7. Release workflow: turn on Windows and Linux and add both to `publish`. Windows: a zip with `Bugbell.exe`. Linux: a `.tar.gz` with the binary, the icon, a `.desktop` file and a short `INSTALL.txt`; add a `.deb` only if it is simple with the tools at hand. SHA-256 files for each, `overwrite` as for macOS. Build the arm64 Mac app on `macos-26-intel` too, as CI does (D67), with the same processor check. The README's file names are filled in by the workflow: check that it does so for the new files.
8. Try the packaging steps on your branch as CI artifacts, so that the release runs nothing for the first time. Never start the Release workflow.
9. Docs: `README.md` (Install table, first start on each system, SmartScreen on Windows, tray support on Linux, what was tested by hand and what not), `CHANGELOG.md`, `THIRD_PARTY_NOTICES.md` when the crates change, `AGENTS.md`, and the website's install section. Say plainly that Windows and Linux are a preview: built and tested automatically, not yet tried by hand.
10. Commits are `feat:[#10] <summary>` on branch `part-10`; the advisor pushes (as in D65). Record facts F1001 onward.

## Done when

- Clippy, all tests, the release builds and the smoke tests are green on macOS, Windows and Linux at the head commit.
- The packages of all three systems exist as CI artifacts with the right content.
- The Release workflow publishes macOS, Windows and Linux, and every step of it that can be tried without a release was tried.
- macOS behaves as before: its tests are unchanged and pass.

## Review before ending

- Read `release.yml` once from top to bottom as if a release ran: what is left when one job fails?
- Read the README's install section as a Windows user and as a Linux user.
- Tick this part in README Status and add your `Part 10:` block to Handoff.
