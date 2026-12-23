# Part 7g: GPUI shell and Settings window

## Goal

Bugbell starts and runs on GPUI: event loop, tray, background checks, and the Settings window in the new look. The Issue and Templates windows follow in part 7h on the same branch, `gpui`, so this part is not merged by itself: Slint and GPUI cannot share one event loop, and `main` must keep a complete app.

## Read first

- `README.md` (Rules, Architecture, Decisions D5, D25, D36, D37, D42, D46 to D49).
- The `Part 7f:` Handoff block and facts F7f01 onward: start only if the user said go.
- `src/ui/`, `src/app.rs`, `src/main.rs`, `src/actions/settings_form.rs`, `resources/ui/settings.slint`.
- The trial code: `git show origin/part-7f:src/bin/gpui_trial.rs`.
- For layout ideas only: `git show origin/part-7d:resources/ui/settings.slint` and `git show origin/part-7d:resources/readme/settings-dark.png`.

## Known facts

- Logic already lives outside the UI: `actions/`, `services/`, `jobs/` and `config/` do not use Slint. Only `build.rs`, `resources/ui/`, `src/ui/` and the two window tests do (checked 2026-12-23 at `69b3f2e`).
- `src/ui/mod.rs` keeps a `UiContext` in a thread local and receives poll results with `slint::invoke_from_event_loop`; `src/ui/tray.rs` does the same for menu events.
- Brand colours (D25): bell red `#E5484D`, gold `#F5B83D`, dark navy `#1F2430`.
- Part 7d was dropped (D47), but its branch `part-7d` stays on GitHub. Its `mapping_problem` in `src/actions/settings_form.rs` checks the Projects lines while the user types.

- From the trial (D50): the tray works with GPUI, and `WindowingRequest::Headless` gives no Dock icon while windows still open (F7f05, F7f11). An open window takes about 110M and idle after closing about 25M (F7f03, F7f12). Tab types a tab character in a GPUI Kit `Textarea` (F7f07).

## Steps

1. Move the app's shell to GPUI: `ui::run` starts the application with the accessory policy and explicit quit; the UI context becomes GPUI state; poll results and tray menu events reach the main thread through a channel, no timers. `bugbell mcp` must still start without touching GPUI.
2. Keep today's behaviour: no window opens by itself, except Settings when no token is saved; Quit stops the poll thread; one window of each kind, brought to the front when opened again.
3. Theme in `src/ui/theme.rs`, on top of GPUI Kit's themes: spacing, text sizes, corner radii, the brand accent for the one primary button per window, light and dark following the system live.
4. Settings window in `src/ui/windows/settings.rs`, in titled sections: Sentry (URL, organization, token with Remove, Test connection with its result as an icon and colour), Checking (interval, snooze, issues per load), Claude (open in, command, Prompt templates), Projects (labelled editor, example line, inline check while typing), General (start at login). Cancel and Save at the bottom right, Save as the primary button. A refused Save shows its reason in red. Return saves from a one-line field, Escape closes, and Tab leaves the Projects editor for the next control.
5. The token field is masked, starts empty, never shows or logs a saved token, and is cleared when the window closes.
6. Until part 7h, Review issues and Prompt templates open a plain window that says they come next.
7. Replace the Slint part of the window tests for Settings with headless GPUI tests: save, refused save, cancel, Escape, and the token field starting empty.
8. Commit as `feat:[#18] <summary>` on branch `gpui`, push, and get CI green (no local builds, D33). Guide the user through Settings on the CI-built app, one step at a time (D45), in light and dark mode, and check `settings.json` yourself. In the same check, cover what the trial left open (F7f13): the notification seen on screen, typing and pasting by hand, Tab order, an open window coming to the front, no Dock icon. Measure size and memory as in F7f03 and F7f12: idle at start, Settings open, one minute after closing. Record facts F7g01 onward.

## Done when

- CI is green on `gpui`, and the existing tests for actions, services and jobs pass without edits to their expectations.
- Settings loads and saves every field that it did before; the user approved its look in light and dark mode.
- Tray, pause, check now, notifications, start at login and `bugbell mcp` still work.
- Each open check from F7f13 has a result, and size and memory are recorded.
- The branch is pushed and not merged.

## Review before ending

- Compare the new Settings field by field with `resources/ui/settings.slint`.
- Search the diff for anything that prints or logs the token.
- Tick this part in README Status and add your `Part 7g:` block to Handoff.
