# Part 1: scaffold and spike

## Goal

Create the Cargo package with all dependencies, and prove with a small spike in `src/main.rs` that the risky pieces work together on macOS with only the Command Line Tools: a tray icon with a menu, the Slint event loop running with no window open, a Slint window shown and hidden from the tray, a desktop notification, and a keychain read and write. Record every API and feature-flag fact in `facts.md`. Real modules come in parts 2 to 5; the spike code is replaced in part 5.

## Read first

- `README.md` (Base, Rules, Architecture, Decisions D2, D3, D8).
- Nothing else in the plan folder.

## Known facts

- Crate versions and toolchain: see README Base (checked 2026-12-18).
- Also check in this part: the Slint license terms for an MIT app (D15), from `~/.cargo/registry/src/*/slint-1.19.1/LICENSE*` and the Royalty-free Desktop license text; record the attribution it requires as a fact.
- Unverified, to check in this part: the Slint feature names for a winit backend with the software renderer and system fonts; whether `slint::run_event_loop_until_quit` exists in 1.19; how `tray-icon` 0.28 must be created on macOS (main thread, after the event loop starts); whether `MenuEvent::set_event_handler` can forward to `slint::invoke_from_event_loop`; which `keyring` 4.x features select the macOS, Windows and Linux stores; whether `notify-rust` shows a notification from an unbundled binary on macOS.

## Steps

1. `cargo new --lib bugbell` in the maintainer's workspace folder, then add `src/main.rs` so the package has a lib and a bin. Set `edition = "2024"` if the toolchain accepts it, else 2021, and record which in `facts.md`.
2. Add dependencies at the versions in README Base. Before choosing Slint features, read the downloaded crate's manifest (`~/.cargo/registry/src/*/slint-1.19.1/Cargo.toml`) and pick: winit backend, software renderer, system fonts, no Qt, no femtovg if the software renderer works. Add `slint-build` as a build dependency and a `build.rs` compiling `ui/app.slint`. Record the chosen features as facts.
3. Read the `keyring` 4.2.0 manifest and README for platform features; enable the macOS keychain, Windows credential store and Linux secret service. Record as a fact.
4. Write a throwaway `ui/app.slint` with one window (a label and a Close button) and a spike `main.rs` that:
   - starts the Slint event loop with no window shown and keeps it running until Quit;
   - creates a tray icon (a generated 32x32 RGBA circle, template mode on macOS) with menu items Show window, Notify, Keychain test, Quit, created on the main thread after the loop starts (for example from `slint::Timer::single_shot`);
   - forwards menu events to the UI thread without polling if the API allows it, else with a 200 ms `slint::Timer`;
   - Show window shows the Slint window; closing it hides it and the app keeps running;
   - Notify sends a `notify-rust` notification;
   - Keychain test writes `test-token` to service `bugbell-spike`, reads it back, compares, deletes it, and prints only `keychain ok` or the error kind (never the value).
5. Build in the Terminal panel: `cargo build` in `the repository root`. Fix errors until it builds. Clean stop point: after it builds.
6. Run `cargo run` in the Terminal panel and ask the user to click each tray menu item and say what they saw (tray icon visible, window shows and hides, notification appears, `keychain ok` printed). Record each result as a fact. If the notification does not appear from the unbundled binary, record that; part 7 bundles the app and rechecks.
7. Measure idle memory of the running spike after the window was shown and hidden: `ps -o rss= -p <pid>` and record it as a fact.
8. Remove the spike-only keychain entry if step 4 left it. Leave the spike code in place for part 5 to replace.

## Done when

- `cargo build` succeeds with only the Command Line Tools.
- `facts.md` has entries for: edition, Slint features, event loop with no window, tray creation on macOS, menu event forwarding, keyring features, keychain round trip, notification result, idle memory.
- The user confirmed the tray, window and notification behavior, or `facts.md` says exactly what failed.

## Review before ending

- Re-read each new fact and confirm its Source points at a real file or command output.
- Confirm no token value, real org or project name is in the code.
- Tick this part in README Status and rewrite README Handoff.
