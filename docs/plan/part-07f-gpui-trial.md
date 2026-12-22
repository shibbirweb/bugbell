# Part 7f: GPUI trial

## Goal

A small trial app on a branch that shows whether GPUI, through GPUI Kit, can carry Bugbell (D46): tray, windows, look, memory and size. It ends with the user's go or no-go. The trial code is never merged; the real switch is parts 7g and 7h.

## Read first

- `README.md` (Rules, Decisions D2, D3, D5, D33, D45, D46 to D48).
- `facts.md`: F12, F13 (tray and menu events), F701, F702, F710 (size and memory today).
- `src/ui/tray.rs`, `src/ui/mod.rs`, `scripts/bundle-macos.sh`, `.github/workflows/ci.yml`.

## Known facts

Read by the advisor on 2026-12-23 from the published crates and crates.io; nothing was built or run.

- `gpui-kit` 1.1.0 (Apache-2.0) is the one crate to depend on. It re-exports GPUI (`gpui` and `gpui_platform`, both pinned to 0.3.0) and the styled `gpui-component` 1.1.0. Its default features are `gpui-pre`, `component`, `assets`, `x11`, `web-threads`. `gpui-pre` is only the feature's old name; it selects the official GPUI.
- No full Xcode is needed on paper: `gpui-kit` turns on `runtime_shaders` for `gpui_platform`, so the Metal shaders are compiled when the app runs, not by Xcode's `metal` tool. CI runners have Xcode, so a green CI does not prove this by itself.
- A menu bar app with windows is a supported case: `ActivationPolicy::Accessory` is documented for "an accessory app that shows windows, such as a menu bar utility". `Application::with_windowing(WindowingRequest::Headless)` starts without a Dock icon. The default policy is `Regular`, and GPUI sets it itself at launch, so `LSUIElement` in `Info.plist` is not enough.
- `QuitMode::Explicit` keeps the app running with no window. It is the default on macOS only, so set it with `with_quit_mode` for every system.
- GPUI and GPUI Kit have no tray of their own (no `NSStatusItem` in their sources), so `tray-icon` stays. Whether the two work together is not known.
- Start of an app: `gpui_kit::application().run(|cx| { gpui_kit::init(cx); gpui_kit::open_window(...) })`.
- GPUI draws with Metal on the GPU; Slint draws in software here. GPUI is before 1.0 and may break its API in any release.
- To beat or stay near: 36.0M to 52.4M physical footprint when idle after windows were used (F710); size in F701 and F702.

## Steps

1. On the branch, add an extra binary `gpui-trial` (`src/bin/gpui_trial.rs`) that does not use the `app` library, with `gpui-kit = "=1.1.0"`. Do not change the existing app.
2. Trial app: accessory policy, explicit quit, no window at start, the tray icon from `resources/icons/tray-36.png` with a menu: Show window, Notify, Quit. Pass menu events from their thread to GPUI's main thread through a channel read by a task started with `cx.spawn`, no timer.
3. One sample Issue window with made-up issues (`WEB-1` in `web-backend`): sidebar list with status badges, a New / All assigned switch, a details header, a select, a multi-line prompt editor, and a primary and a secondary button. Follow the system light or dark appearance. Closing it must free the window, and Show window must open it again or bring it to the front.
4. Add a CI step for this branch that builds and bundles the trial as its own app artifact, with its own bundle identifier (`io.github.shibbirweb.bugbell.trial`), so it never touches Bugbell's settings or keychain entry. In a second CI step, build it with `DEVELOPER_DIR=/Library/Developer/CommandLineTools`, to show that the Command Line Tools are enough. If the runner has no such folder, record that as not proven.
5. One headless window test with `gpui-kit`'s `test-support` that clicks a button and checks the result, to show that parts 7g and 7h can test their windows in CI.
6. Push, get CI green, download the trial app. Measure it yourself, the way F710 did: app and binary size; RSS and physical footprint at start with no window, with the window open, and one minute after closing it; CPU when idle.
7. Guide the user one step at a time (D45): the icon appears, no Dock icon, the menu works, the window opens, closes and opens again, typing and pasting work in the editor, Tab moves the focus, light and dark mode both look right, a notification appears, Quit ends it.
8. Record everything as facts F7f01 onward. Give the user a short table, Slint against GPUI (size, memory, problems found), and ask: go on with GPUI, or stay with Slint? Record the answer as a Decision.

## Done when

- Each check in steps 2 to 7 has a recorded result in `facts.md`: worked, failed or not proven.
- Size and memory of the trial stand next to F702 and F710.
- The user's go or no-go is a Decision in README.
- The branch is pushed and not merged.

## Review before ending

- Re-read the measurements against the command output they came from.
- If the answer is no-go, mark parts 7g and 7h as waiting in Handoff and leave the next step to the advisor.
- Tick this part in README Status and add your `Part 7f:` block to Handoff.
